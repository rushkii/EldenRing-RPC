use std::{
    cell::Cell,
    ffi::c_void,
    io,
    sync::{
        mpsc::{self, Receiver, Sender},
        OnceLock,
    },
    thread,
};

use windows::{
    core::{w, PCWSTR},
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM},
        System::LibraryLoader::GetModuleHandleW,
        UI::{
            Shell::{
                Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE,
                NOTIFYICONDATAW,
            },
            WindowsAndMessaging::{
                AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu,
                DestroyWindow, DispatchMessageW, GetCursorPos, GetMessageW, LoadIconW,
                PostMessageW, PostQuitMessage, RegisterClassW, RegisterWindowMessageW,
                SetForegroundWindow, SetMenuDefaultItem, TrackPopupMenu, TranslateMessage,
                IDI_APPLICATION, MF_SEPARATOR, MF_STRING, MSG, TPM_RETURNCMD, TPM_RIGHTBUTTON,
                WINDOW_EX_STYLE, WM_APP, WM_CLOSE, WM_DESTROY, WM_NULL, WNDCLASSW, WS_OVERLAPPED,
            },
        },
    },
};

use super::{
    icon_click, IconClick, MenuCommand, TrayEvent, OPEN_MENU_LABEL, QUIT_MENU_LABEL, TRAY_TOOLTIP,
};

const TRAY_CLASS_NAME: PCWSTR = w!("EldenRingRpcTray");
const TRAY_CALLBACK_MESSAGE: u32 = WM_APP + 1;
const TRAY_ICON_ID: u32 = 1;

thread_local! {
    static EVENT_SENDER: Cell<Option<Sender<TrayEvent>>> = const { Cell::new(None) };
}

/// Explorer broadcasts this after it restarts; every tray icon must be added again.
fn taskbar_created_message() -> u32 {
    static MESSAGE: OnceLock<u32> = OnceLock::new();
    *MESSAGE.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) })
}

/// The icon and its hidden owner window, which live on their own thread with
/// their own message loop.
pub struct TrayIcon {
    // HWND is not Send; the raw value is only handed back to PostMessageW.
    owner_window: isize,
}

impl TrayIcon {
    pub fn start() -> io::Result<(Self, Receiver<TrayEvent>)> {
        let (event_sender, events) = mpsc::channel();
        let (ready_sender, ready) = mpsc::channel();
        thread::Builder::new()
            .name("tray".into())
            .spawn(move || run_tray_thread(event_sender, ready_sender))?;
        let owner_window = ready
            .recv()
            .map_err(|_| io::Error::other("the tray thread stopped"))??;
        Ok((Self { owner_window }, events))
    }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        let owner_window = HWND(self.owner_window as *mut c_void);
        // Removed here rather than on the tray thread: when the app is quitting,
        // the process can exit before that thread runs, leaving a ghost icon.
        remove_icon(owner_window);
        let _ = unsafe { PostMessageW(Some(owner_window), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }
}

fn run_tray_thread(event_sender: Sender<TrayEvent>, ready_sender: Sender<io::Result<isize>>) {
    EVENT_SENDER.with(|sender| sender.set(Some(event_sender)));
    let owner_window = match create_owner_window() {
        Ok(owner_window) => owner_window,
        Err(error) => {
            let _ = ready_sender.send(Err(error));
            return;
        }
    };
    if let Err(error) = add_icon(owner_window) {
        unsafe {
            let _ = DestroyWindow(owner_window);
        }
        let _ = ready_sender.send(Err(error));
        return;
    }
    let _ = ready_sender.send(Ok(owner_window.0 as isize));

    let mut message = MSG::default();
    while unsafe { GetMessageW(&mut message, None, 0, 0) }.as_bool() {
        unsafe {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

fn create_owner_window() -> io::Result<HWND> {
    let _ = taskbar_created_message();
    unsafe {
        let instance = GetModuleHandleW(None).map_err(io::Error::other)?;
        let class = WNDCLASSW {
            lpfnWndProc: Some(tray_window_proc),
            hInstance: instance.into(),
            lpszClassName: TRAY_CLASS_NAME,
            ..Default::default()
        };
        // Fails harmlessly when the class is already registered by an earlier tray.
        RegisterClassW(&class);
        // A real (never shown) top-level window: message-only windows do not
        // receive the TaskbarCreated broadcast.
        CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            TRAY_CLASS_NAME,
            PCWSTR::null(),
            WS_OVERLAPPED,
            0,
            0,
            0,
            0,
            None,
            None,
            Some(instance.into()),
            None,
        )
        .map_err(io::Error::other)
    }
}

fn icon_data(owner_window: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: owner_window,
        uID: TRAY_ICON_ID,
        ..Default::default()
    }
}

fn add_icon(owner_window: HWND) -> io::Result<()> {
    let mut data = icon_data(owner_window);
    data.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
    data.uCallbackMessage = TRAY_CALLBACK_MESSAGE;
    data.hIcon = unsafe { LoadIconW(None, IDI_APPLICATION) }.map_err(io::Error::other)?;
    copy_tooltip(&mut data.szTip, TRAY_TOOLTIP);
    if unsafe { Shell_NotifyIconW(NIM_ADD, &data) }.as_bool() {
        Ok(())
    } else {
        Err(io::Error::other("Shell_NotifyIconW refused the icon"))
    }
}

fn remove_icon(owner_window: HWND) {
    let data = icon_data(owner_window);
    unsafe {
        let _ = Shell_NotifyIconW(NIM_DELETE, &data);
    }
}

fn copy_tooltip(buffer: &mut [u16], text: &str) {
    // Keep the last slot for the terminating zero.
    let capacity = buffer.len().saturating_sub(1);
    for (slot, unit) in buffer.iter_mut().zip(text.encode_utf16().take(capacity)) {
        *slot = unit;
    }
}

fn send_event(event: TrayEvent) {
    EVENT_SENDER.with(|sender| {
        if let Some(event_sender) = sender.take() {
            let _ = event_sender.send(event);
            sender.set(Some(event_sender));
        }
    });
}

fn show_menu(owner_window: HWND) -> Option<MenuCommand> {
    unsafe {
        let menu = CreatePopupMenu().ok()?;
        let open_label = wide(OPEN_MENU_LABEL);
        let quit_label = wide(QUIT_MENU_LABEL);
        let built = AppendMenuW(
            menu,
            MF_STRING,
            MenuCommand::Open as usize,
            PCWSTR(open_label.as_ptr()),
        )
        .and_then(|_| AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null()))
        .and_then(|_| {
            AppendMenuW(
                menu,
                MF_STRING,
                MenuCommand::Quit as usize,
                PCWSTR(quit_label.as_ptr()),
            )
        });
        let mut cursor = POINT::default();
        let chosen = if built.is_ok() && GetCursorPos(&mut cursor).is_ok() {
            let _ = SetMenuDefaultItem(menu, MenuCommand::Open as u32, 0);
            // Without the foreground switch the menu would not close when the
            // user clicks elsewhere.
            let _ = SetForegroundWindow(owner_window);
            let chosen = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON,
                cursor.x,
                cursor.y,
                None,
                owner_window,
                None,
            );
            let _ = PostMessageW(Some(owner_window), WM_NULL, WPARAM(0), LPARAM(0));
            MenuCommand::from_id(chosen.0 as usize)
        } else {
            None
        };
        let _ = DestroyMenu(menu);
        chosen
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

unsafe extern "system" fn tray_window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match message {
        TRAY_CALLBACK_MESSAGE => {
            match icon_click(lparam.0 as u32) {
                IconClick::ShowWindow => send_event(TrayEvent::ShowWindow),
                IconClick::OpenMenu => {
                    if let Some(command) = show_menu(window) {
                        send_event(command.event());
                    }
                }
                IconClick::Ignore => {}
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            unsafe {
                let _ = DestroyWindow(window);
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            remove_icon(window);
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ if message == taskbar_created_message() => {
            if let Err(error) = add_icon(window) {
                eprintln!("warning: could not restore the tray icon: {error}");
            }
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(window, message, wparam, lparam) },
    }
}
