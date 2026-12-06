//! The notification-area icon that keeps the app reachable while its window
//! is hidden. Left-click shows the window; the right-click menu shows it or quits.

#[cfg(windows)]
mod win32;

use std::sync::mpsc::Receiver;

pub const TRAY_TOOLTIP: &str = "EldenRing RPC";
pub const OPEN_MENU_LABEL: &str = "Open EldenRing RPC";
pub const QUIT_MENU_LABEL: &str = "Quit";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayEvent {
    ShowWindow,
    Quit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MenuCommand {
    Open = 1,
    Quit = 2,
}

impl MenuCommand {
    fn from_id(id: usize) -> Option<Self> {
        [Self::Open, Self::Quit]
            .into_iter()
            .find(|command| *command as usize == id)
    }

    fn event(self) -> TrayEvent {
        match self {
            Self::Open => TrayEvent::ShowWindow,
            Self::Quit => TrayEvent::Quit,
        }
    }
}

/// What a mouse message on the icon asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IconClick {
    ShowWindow,
    OpenMenu,
    Ignore,
}

const WM_LBUTTONUP: u32 = 0x0202;
const WM_LBUTTONDBLCLK: u32 = 0x0203;
const WM_RBUTTONUP: u32 = 0x0205;

fn icon_click(mouse_message: u32) -> IconClick {
    match mouse_message {
        WM_LBUTTONUP | WM_LBUTTONDBLCLK => IconClick::ShowWindow,
        WM_RBUTTONUP => IconClick::OpenMenu,
        _ => IconClick::Ignore,
    }
}

/// Removes the icon when dropped.
pub struct Tray {
    #[cfg(windows)]
    _icon: win32::TrayIcon,
}

/// `None` when the icon cannot be created; the caller then must not hide the
/// window, or the app would be unreachable.
pub fn start_tray() -> Option<(Tray, Receiver<TrayEvent>)> {
    #[cfg(windows)]
    {
        match win32::TrayIcon::start() {
            Ok((icon, events)) => Some((Tray { _icon: icon }, events)),
            Err(error) => {
                eprintln!("warning: could not create the tray icon: {error}");
                None
            }
        }
    }
    #[cfg(not(windows))]
    {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn left_click_and_double_click_show_the_window() {
        assert_eq!(icon_click(WM_LBUTTONUP), IconClick::ShowWindow);
        assert_eq!(icon_click(WM_LBUTTONDBLCLK), IconClick::ShowWindow);
    }

    #[test]
    fn right_click_opens_the_menu() {
        assert_eq!(icon_click(WM_RBUTTONUP), IconClick::OpenMenu);
    }

    #[test]
    fn mouse_moves_and_presses_are_ignored() {
        const WM_MOUSEMOVE: u32 = 0x0200;
        const WM_LBUTTONDOWN: u32 = 0x0201;
        assert_eq!(icon_click(WM_MOUSEMOVE), IconClick::Ignore);
        assert_eq!(icon_click(WM_LBUTTONDOWN), IconClick::Ignore);
    }

    #[test]
    fn menu_ids_map_to_events() {
        assert_eq!(
            MenuCommand::from_id(1).map(MenuCommand::event),
            Some(TrayEvent::ShowWindow)
        );
        assert_eq!(
            MenuCommand::from_id(2).map(MenuCommand::event),
            Some(TrayEvent::Quit)
        );
    }

    #[test]
    fn a_dismissed_menu_returns_no_event() {
        assert_eq!(MenuCommand::from_id(0), None);
    }
}
