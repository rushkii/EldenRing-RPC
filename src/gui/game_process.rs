//! Whether Elden Ring is running, from the process list only: no hook, no
//! handle to the game, no memory reads, so anti-cheat has nothing to see.

const GAME_EXECUTABLE: &str = "eldenring.exe";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameConnectAction {
    Connect,
    Disconnect,
    Nothing,
}

pub fn is_game_executable(executable_name: &str) -> bool {
    executable_name.eq_ignore_ascii_case(GAME_EXECUTABLE)
}

/// `false` when the process list cannot be read, so a failure never connects.
pub fn game_is_running() -> bool {
    #[cfg(windows)]
    {
        process_list::any_process(is_game_executable)
    }
    #[cfg(not(windows))]
    {
        false
    }
}

#[cfg(windows)]
mod process_list {
    use windows::Win32::{
        Foundation::CloseHandle,
        System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
            TH32CS_SNAPPROCESS,
        },
    };

    pub fn any_process(matches: impl Fn(&str) -> bool) -> bool {
        // SAFETY: the snapshot handle is closed below on every path; the entry
        // is a plain struct whose size field is set as the API requires.
        unsafe {
            let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
                return false;
            };
            let mut entry = PROCESSENTRY32W {
                dwSize: size_of::<PROCESSENTRY32W>() as u32,
                ..Default::default()
            };
            let mut found = false;
            let mut has_entry = Process32FirstW(snapshot, &mut entry).is_ok();
            while has_entry && !found {
                found = matches(&executable_name(&entry));
                has_entry = Process32NextW(snapshot, &mut entry).is_ok();
            }
            let _ = CloseHandle(snapshot);
            found
        }
    }

    fn executable_name(entry: &PROCESSENTRY32W) -> String {
        let length = entry
            .szExeFile
            .iter()
            .position(|unit| *unit == 0)
            .unwrap_or(entry.szExeFile.len());
        String::from_utf16_lossy(&entry.szExeFile[..length])
    }
}

/// What the Discord connection should do after a game check. `previous` is
/// `None` on the first check after start. Only changes act, so a manual
/// Connect or Disconnect holds until the game starts or quits.
/// `session_live`: a connection is wanted and its session is open; connecting
/// again would replace it, clearing the presence and spending updates.
pub fn game_connect_action(
    previous: Option<bool>,
    running: bool,
    connect_while_game_runs: bool,
    session_live: bool,
) -> GameConnectAction {
    if !connect_while_game_runs || previous == Some(running) {
        return GameConnectAction::Nothing;
    }
    match (previous, running) {
        (_, true) if session_live => GameConnectAction::Nothing,
        (_, true) => GameConnectAction::Connect,
        (Some(true), false) => GameConnectAction::Disconnect,
        (_, false) => GameConnectAction::Nothing,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(windows)]
    fn the_process_list_finds_a_running_process() {
        let current_exe = std::env::current_exe().unwrap();
        let own_name = current_exe
            .file_name()
            .unwrap()
            .to_string_lossy()
            .into_owned();

        assert!(process_list::any_process(
            |name| name.eq_ignore_ascii_case(&own_name)
        ));
        assert!(!process_list::any_process(
            |name| name == "no-such-process.exe"
        ));
    }

    #[test]
    fn the_game_executable_matches_in_any_case() {
        assert!(is_game_executable("eldenring.exe"));
        assert!(is_game_executable("EldenRing.exe"));
        assert!(!is_game_executable("start_protected_game.exe"));
        assert!(!is_game_executable("eldenring.exe.bak"));
    }

    #[test]
    fn starting_the_game_connects() {
        assert_eq!(
            game_connect_action(Some(false), true, true, false),
            GameConnectAction::Connect
        );
        assert_eq!(
            game_connect_action(None, true, true, false),
            GameConnectAction::Connect
        );
    }

    #[test]
    fn starting_the_game_keeps_a_live_wanted_session() {
        assert_eq!(
            game_connect_action(Some(false), true, true, true),
            GameConnectAction::Nothing
        );
        assert_eq!(
            game_connect_action(None, true, true, true),
            GameConnectAction::Nothing
        );
        assert_eq!(
            game_connect_action(Some(true), false, true, true),
            GameConnectAction::Disconnect
        );
    }

    #[test]
    fn quitting_the_game_disconnects() {
        assert_eq!(
            game_connect_action(Some(true), false, true, false),
            GameConnectAction::Disconnect
        );
    }

    #[test]
    fn no_game_at_start_and_no_change_do_nothing() {
        assert_eq!(
            game_connect_action(None, false, true, false),
            GameConnectAction::Nothing
        );
        assert_eq!(
            game_connect_action(Some(true), true, true, false),
            GameConnectAction::Nothing
        );
        assert_eq!(
            game_connect_action(Some(false), false, true, false),
            GameConnectAction::Nothing
        );
    }

    #[test]
    fn the_game_is_ignored_when_the_setting_is_off() {
        assert_eq!(
            game_connect_action(Some(false), true, false, false),
            GameConnectAction::Nothing
        );
        assert_eq!(
            game_connect_action(Some(true), false, false, false),
            GameConnectAction::Nothing
        );
    }
}
