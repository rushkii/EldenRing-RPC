//! Hiding the main window to the tray and bringing it back. GPUI has no hide
//! for a single window on Windows, so this goes through the native handle.

use gpui_kit::gpui::Window;

pub fn hide_window(window: &Window) {
    #[cfg(windows)]
    if let Some(native) = native::window(window) {
        native::hide(native);
    }
}

pub fn show_window(window: &mut Window) {
    #[cfg(windows)]
    if let Some(native) = native::window(window) {
        native::show(native);
    }
    window.activate_window();
}

#[cfg(windows)]
mod native {
    use gpui_kit::gpui::Window;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::{
        Foundation::HWND,
        UI::WindowsAndMessaging::{
            IsIconic, SetForegroundWindow, ShowWindow, SW_HIDE, SW_RESTORE, SW_SHOW,
        },
    };

    pub fn window(window: &Window) -> Option<HWND> {
        // Window also has an inherent `window_handle` for GPUI's own handle.
        match HasWindowHandle::window_handle(window).ok()?.as_raw() {
            RawWindowHandle::Win32(handle) => Some(HWND(handle.hwnd.get() as *mut _)),
            _ => None,
        }
    }

    pub fn hide(window: HWND) {
        unsafe {
            let _ = ShowWindow(window, SW_HIDE);
        }
    }

    pub fn show(window: HWND) {
        unsafe {
            let command = if IsIconic(window).as_bool() {
                SW_RESTORE
            } else {
                SW_SHOW
            };
            let _ = ShowWindow(window, command);
            let _ = SetForegroundWindow(window);
        }
    }
}
