use crate::wayland::{self, Event, Request};
use cosmic::{Element, Task, app, iced::Subscription, surface};

#[derive(Default)]
pub struct Applet {
    core: cosmic::Core,
    wayland_tx: Option<cosmic::cctk::sctk::reexports::calloop::channel::Sender<Request>>,
    minimize_supported: bool,
}

#[derive(Clone, Debug)]
pub enum Message {
    Surface(surface::Action),
    Toggle,
    Wayland(Event),
}

impl cosmic::Application for Applet {
    type Executor = cosmic::SingleThreadExecutor;
    type Flags = ();
    type Message = Message;

    const APP_ID: &'static str = "com.github.tausif35.CosmicAppletShowDesktop";

    fn core(&self) -> &cosmic::Core {
        &self.core
    }

    fn core_mut(&mut self) -> &mut cosmic::Core {
        &mut self.core
    }

    fn init(core: cosmic::Core, _flags: Self::Flags) -> (Self, app::Task<Message>) {
        (
            Self {
                core,
                ..Self::default()
            },
            Task::none(),
        )
    }

    fn update(&mut self, message: Message) -> app::Task<Message> {
        match message {
            Message::Surface(action) => {
                return cosmic::task::message(cosmic::Action::Cosmic(
                    cosmic::app::Action::Surface(action),
                ));
            }
            Message::Toggle => {
                if let Some(tx) = &self.wayland_tx {
                    if tx.send(Request::Toggle).is_err() {
                        tracing::error!("show-desktop Wayland worker is unavailable");
                    }
                } else {
                    tracing::warn!("show-desktop Wayland worker is not ready");
                }
            }
            Message::Wayland(event) => match event {
                Event::Ready(tx) => self.wayland_tx = Some(tx),
                Event::Capability(supported) => {
                    self.minimize_supported = supported;
                    if !supported {
                        tracing::warn!(
                            "COSMIC compositor does not advertise window minimization support"
                        );
                    }
                }
                Event::Finished(error) => {
                    self.wayland_tx = None;
                    self.minimize_supported = false;
                    tracing::error!(%error, "show-desktop Wayland worker stopped");
                }
            },
        }

        Task::none()
    }

    fn subscription(&self) -> Subscription<Message> {
        wayland::subscription().map(Message::Wayland)
    }

    fn view(&self) -> Element<'_, Message> {
        let button = self
            .core
            .applet
            .icon_button("display-symbolic")
            .on_press(Message::Toggle);

        Element::from(self.core.applet.applet_tooltip::<Message>(
            button,
            "Show Desktop",
            false,
            Message::Surface,
            None,
        ))
    }

    fn style(&self) -> Option<cosmic::iced::theme::Style> {
        Some(cosmic::applet::style())
    }
}
