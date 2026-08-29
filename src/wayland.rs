use cosmic::cctk::{
    self,
    cosmic_protocols::{
        toplevel_info::v1::client::zcosmic_toplevel_handle_v1,
        toplevel_management::v1::client::zcosmic_toplevel_manager_v1,
    },
    sctk::{
        self,
        output::{OutputHandler, OutputState},
        reexports::{calloop, calloop_wayland_source::WaylandSource},
        registry::{ProvidesRegistryState, RegistryState},
    },
    toplevel_info::{ToplevelInfoHandler, ToplevelInfoState},
    toplevel_management::{ToplevelManagerHandler, ToplevelManagerState},
    wayland_client::{
        Connection, QueueHandle, WEnum, globals::registry_queue_init, protocol::wl_output,
    },
    wayland_protocols::ext::{
        foreign_toplevel_list::v1::client::ext_foreign_toplevel_handle_v1::ExtForeignToplevelHandleV1,
        workspace::v1::client::ext_workspace_handle_v1::{self, ExtWorkspaceHandleV1},
    },
    workspace::{WorkspaceHandler, WorkspaceState},
};
use cosmic::iced::{Subscription, futures, stream};
use cosmic_applet_show_desktop::show_desktop::{Action, ShowDesktop, Window};
use futures::SinkExt;
use std::os::{
    fd::{FromRawFd, RawFd},
    unix::net::UnixStream,
};

#[derive(Clone, Debug)]
pub enum Event {
    Ready(calloop::channel::Sender<Request>),
    Capability(bool),
    Finished(String),
}

#[derive(Clone, Debug)]
pub enum Request {
    Toggle,
}

pub fn subscription() -> Subscription<Event> {
    Subscription::run_with(std::any::TypeId::of::<Event>(), |_| {
        stream::channel(
            4,
            move |mut output: futures::channel::mpsc::Sender<Event>| async move {
                let (request_tx, request_rx) = calloop::channel::channel();
                let worker_output = output.clone();

                if output.send(Event::Ready(request_tx)).await.is_err() {
                    return;
                }

                std::thread::spawn(move || {
                    if let Err(error) = run_worker(worker_output.clone(), request_rx) {
                        let _ = futures::executor::block_on(
                            worker_output.clone().send(Event::Finished(error)),
                        );
                    }
                });

                futures::future::pending().await
            },
        )
    })
}

struct State {
    exit: bool,
    output: futures::channel::mpsc::Sender<Event>,
    connection: Connection,
    registry_state: RegistryState,
    output_state: OutputState,
    workspace_state: WorkspaceState,
    toplevel_info_state: ToplevelInfoState,
    toplevel_manager_state: ToplevelManagerState,
    active_workspaces: Vec<ExtWorkspaceHandleV1>,
    minimize_supported: bool,
    policy: ShowDesktop<ExtForeignToplevelHandleV1>,
}

impl State {
    fn toggle(&mut self) {
        let windows = self
            .toplevel_info_state
            .toplevels()
            .map(|info| {
                let on_active_workspace = self.active_workspaces.is_empty()
                    || info.workspace.is_empty()
                    || self
                        .active_workspaces
                        .iter()
                        .any(|active| info.workspace.contains(active));

                Window {
                    key: info.foreign_toplevel.clone(),
                    on_active_workspace,
                    minimized: info
                        .state
                        .contains(&zcosmic_toplevel_handle_v1::State::Minimized),
                    manageable: info.cosmic_toplevel.is_some(),
                }
            })
            .collect::<Vec<_>>();

        match self.policy.toggle(self.minimize_supported, &windows) {
            Action::Minimize(handles) => {
                for handle in handles {
                    if let Some(toplevel) = self.cosmic_toplevel(&handle) {
                        self.toplevel_manager_state.manager.set_minimized(&toplevel);
                    }
                }
            }
            Action::Restore(handles) => {
                for handle in handles {
                    if let Some(toplevel) = self.cosmic_toplevel(&handle) {
                        self.toplevel_manager_state
                            .manager
                            .unset_minimized(&toplevel);
                    }
                }
            }
            Action::None => {
                if !self.minimize_supported {
                    tracing::warn!("show-desktop request ignored because minimize is unsupported");
                }
            }
        }

        if let Err(error) = self.connection.flush() {
            tracing::error!(%error, "failed to flush show-desktop Wayland requests");
        }
    }

    fn cosmic_toplevel(
        &self,
        handle: &ExtForeignToplevelHandleV1,
    ) -> Option<zcosmic_toplevel_handle_v1::ZcosmicToplevelHandleV1> {
        self.toplevel_info_state
            .info(handle)?
            .cosmic_toplevel
            .clone()
    }
}

fn run_worker(
    output: futures::channel::mpsc::Sender<Event>,
    request_rx: calloop::channel::Channel<Request>,
) -> Result<(), String> {
    let socket = std::env::var("X_PRIVILEGED_WAYLAND_SOCKET")
        .ok()
        .and_then(|fd| fd.parse::<RawFd>().ok())
        .map(|fd| unsafe { UnixStream::from_raw_fd(fd) });

    let connection = if let Some(socket) = socket {
        Connection::from_socket(socket)
    } else {
        Connection::connect_to_env()
    }
    .map_err(|error| format!("failed to connect to the COSMIC Wayland session: {error}"))?;

    let (globals, event_queue) = registry_queue_init(&connection)
        .map_err(|error| format!("failed to read Wayland globals: {error}"))?;
    let mut event_loop = calloop::EventLoop::<State>::try_new()
        .map_err(|error| format!("failed to create Wayland event loop: {error}"))?;
    let queue_handle = event_queue.handle();
    WaylandSource::new(connection.clone(), event_queue)
        .insert(event_loop.handle())
        .map_err(|error| format!("failed to register Wayland event source: {error}"))?;

    event_loop
        .handle()
        .insert_source(request_rx, |event, (), state| match event {
            calloop::channel::Event::Msg(Request::Toggle) => state.toggle(),
            calloop::channel::Event::Closed => state.exit = true,
        })
        .map_err(|error| format!("failed to register applet request channel: {error}"))?;

    let registry_state = RegistryState::new(&globals);
    let mut state = State {
        exit: false,
        output,
        connection,
        output_state: OutputState::new(&globals, &queue_handle),
        workspace_state: WorkspaceState::new(&registry_state, &queue_handle),
        toplevel_info_state: ToplevelInfoState::new(&registry_state, &queue_handle),
        toplevel_manager_state: ToplevelManagerState::new(&registry_state, &queue_handle),
        registry_state,
        active_workspaces: Vec::new(),
        minimize_supported: false,
        policy: ShowDesktop::default(),
    };

    while !state.exit {
        event_loop
            .dispatch(None, &mut state)
            .map_err(|error| format!("Wayland event dispatch failed: {error}"))?;
    }

    Ok(())
}

impl ProvidesRegistryState for State {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }

    sctk::registry_handlers![OutputState,];
}

impl OutputHandler for State {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }

    fn new_output(
        &mut self,
        _connection: &Connection,
        _queue_handle: &QueueHandle<Self>,
        _output: wl_output::WlOutput,
    ) {
    }

    fn update_output(
        &mut self,
        _connection: &Connection,
        _queue_handle: &QueueHandle<Self>,
        _output: wl_output::WlOutput,
    ) {
    }

    fn output_destroyed(
        &mut self,
        _connection: &Connection,
        _queue_handle: &QueueHandle<Self>,
        _output: wl_output::WlOutput,
    ) {
    }
}

impl WorkspaceHandler for State {
    fn workspace_state(&mut self) -> &mut WorkspaceState {
        &mut self.workspace_state
    }

    fn done(&mut self) {
        self.active_workspaces = self
            .workspace_state
            .workspace_groups()
            .filter_map(|group| {
                group
                    .workspaces
                    .iter()
                    .filter_map(|handle| self.workspace_state.workspace_info(handle))
                    .find(|workspace| {
                        workspace
                            .state
                            .contains(ext_workspace_handle_v1::State::Active)
                    })
                    .map(|workspace| workspace.handle.clone())
            })
            .collect();
    }
}

impl ToplevelInfoHandler for State {
    fn toplevel_info_state(&mut self) -> &mut ToplevelInfoState {
        &mut self.toplevel_info_state
    }

    fn new_toplevel(
        &mut self,
        _connection: &Connection,
        _queue_handle: &QueueHandle<Self>,
        _toplevel: &ExtForeignToplevelHandleV1,
    ) {
    }

    fn update_toplevel(
        &mut self,
        _connection: &Connection,
        _queue_handle: &QueueHandle<Self>,
        _toplevel: &ExtForeignToplevelHandleV1,
    ) {
    }

    fn toplevel_closed(
        &mut self,
        _connection: &Connection,
        _queue_handle: &QueueHandle<Self>,
        toplevel: &ExtForeignToplevelHandleV1,
    ) {
        self.policy.remove(toplevel);
    }
}

impl ToplevelManagerHandler for State {
    fn toplevel_manager_state(&mut self) -> &mut ToplevelManagerState {
        &mut self.toplevel_manager_state
    }

    fn capabilities(
        &mut self,
        _connection: &Connection,
        _queue_handle: &QueueHandle<Self>,
        capabilities: Vec<
            WEnum<zcosmic_toplevel_manager_v1::ZcosmicToplelevelManagementCapabilitiesV1>,
        >,
    ) {
        self.minimize_supported = capabilities.iter().any(|capability| {
            matches!(
                capability,
                WEnum::Value(
                    zcosmic_toplevel_manager_v1::ZcosmicToplelevelManagementCapabilitiesV1::Minimize
                )
            )
        });
        let _ = futures::executor::block_on(
            self.output.send(Event::Capability(self.minimize_supported)),
        );
    }
}

sctk::delegate_output!(State);
sctk::delegate_registry!(State);
cctk::delegate_workspace!(State);
cctk::delegate_toplevel_info!(State);
cctk::delegate_toplevel_manager!(State);
