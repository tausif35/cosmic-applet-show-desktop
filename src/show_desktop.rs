#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Window<K> {
    pub key: K,
    pub on_active_workspace: bool,
    pub minimized: bool,
    pub manageable: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Action<K> {
    Minimize(Vec<K>),
    Restore(Vec<K>),
    None,
}

#[derive(Clone, Debug)]
pub struct ShowDesktop<K> {
    restore: Vec<K>,
}

impl<K> Default for ShowDesktop<K> {
    fn default() -> Self {
        Self {
            restore: Vec::new(),
        }
    }
}

impl<K> ShowDesktop<K>
where
    K: Clone + Eq,
{
    pub fn toggle(&mut self, minimize_supported: bool, windows: &[Window<K>]) -> Action<K> {
        if !minimize_supported {
            return Action::None;
        }

        let visible = windows
            .iter()
            .filter(|window| window.on_active_workspace && window.manageable && !window.minimized)
            .map(|window| window.key.clone())
            .collect::<Vec<_>>();

        if !self.restore.is_empty() && visible.is_empty() {
            let restore = self
                .restore
                .drain(..)
                .filter(|key| {
                    windows
                        .iter()
                        .any(|window| &window.key == key && window.manageable)
                })
                .collect::<Vec<_>>();

            return if restore.is_empty() {
                Action::None
            } else {
                Action::Restore(restore)
            };
        }

        self.restore.clone_from(&visible);
        if visible.is_empty() {
            Action::None
        } else {
            Action::Minimize(visible)
        }
    }

    pub fn remove(&mut self, key: &K) {
        self.restore.retain(|candidate| candidate != key);
    }
}

#[cfg(test)]
mod tests {
    use super::{Action, ShowDesktop, Window};

    fn window(
        key: &'static str,
        on_active_workspace: bool,
        minimized: bool,
        manageable: bool,
    ) -> Window<&'static str> {
        Window {
            key,
            on_active_workspace,
            minimized,
            manageable,
        }
    }

    #[test]
    fn minimizes_only_manageable_visible_windows_on_active_workspaces() {
        let mut state = ShowDesktop::default();
        let windows = [
            window("active", true, false, true),
            window("inactive-workspace", false, false, true),
            window("already-minimized", true, true, true),
            window("unmanageable", true, false, false),
        ];

        assert_eq!(
            state.toggle(true, &windows),
            Action::Minimize(vec!["active"])
        );
    }

    #[test]
    fn restores_only_surviving_windows_previously_minimized_by_the_applet() {
        let mut state = ShowDesktop::default();
        let visible = [
            window("editor", true, false, true),
            window("terminal", true, false, true),
        ];
        assert_eq!(
            state.toggle(true, &visible),
            Action::Minimize(vec!["editor", "terminal"])
        );

        state.remove(&"terminal");
        let hidden = [window("editor", true, true, true)];
        assert_eq!(state.toggle(true, &hidden), Action::Restore(vec!["editor"]));
    }

    #[test]
    fn preserves_windows_that_were_already_minimized() {
        let mut state = ShowDesktop::default();
        let windows = [
            window("visible", true, false, true),
            window("preexisting", true, true, true),
        ];
        assert_eq!(
            state.toggle(true, &windows),
            Action::Minimize(vec!["visible"])
        );

        let hidden = [
            window("visible", true, true, true),
            window("preexisting", true, true, true),
        ];
        assert_eq!(
            state.toggle(true, &hidden),
            Action::Restore(vec!["visible"])
        );
    }

    #[test]
    fn does_nothing_when_minimize_is_unsupported() {
        let mut state = ShowDesktop::default();
        let windows = [window("editor", true, false, true)];

        assert_eq!(state.toggle(false, &windows), Action::None);
    }

    #[test]
    fn visible_window_during_restore_state_starts_a_fresh_minimize_operation() {
        let mut state = ShowDesktop::default();
        let original = [window("editor", true, false, true)];
        assert_eq!(
            state.toggle(true, &original),
            Action::Minimize(vec!["editor"])
        );

        let changed = [
            window("editor", true, true, true),
            window("browser", true, false, true),
        ];
        assert_eq!(
            state.toggle(true, &changed),
            Action::Minimize(vec!["browser"])
        );

        let hidden = [
            window("editor", true, true, true),
            window("browser", true, true, true),
        ];
        assert_eq!(
            state.toggle(true, &hidden),
            Action::Restore(vec!["browser"])
        );
    }

    #[test]
    fn empty_desktop_has_no_action() {
        let mut state = ShowDesktop::<&str>::default();

        assert_eq!(state.toggle(true, &[]), Action::None);
    }
}
