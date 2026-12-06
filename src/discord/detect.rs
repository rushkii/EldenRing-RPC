//! Whether the Discord desktop client is running, by listing its IPC named
//! pipes. Listing never connects, so Discord sees nothing.

use std::fs;

// Rust's read_dir rejects the backslash form `\\.\pipe\`; the forward-slash
// spelling of the same namespace lists fine.
const PIPE_NAMESPACE: &str = "//./pipe/";
const IPC_PIPE_PREFIX: &str = "discord-ipc-";
const LAST_IPC_PIPE_NUMBER: u8 = 9;

/// The lowest `discord-ipc-N` (N in 0..=9) among `pipe_names`, the one a
/// client tries first.
pub fn first_discord_pipe<'a>(pipe_names: impl IntoIterator<Item = &'a str>) -> Option<u8> {
    pipe_names
        .into_iter()
        .filter_map(|name| name.strip_prefix(IPC_PIPE_PREFIX))
        .filter(|number| number.len() == 1)
        .filter_map(|number| number.parse::<u8>().ok())
        .filter(|number| *number <= LAST_IPC_PIPE_NUMBER)
        .min()
}

/// `None` when Discord is not running or the pipe namespace cannot be listed.
pub fn running_discord_pipe() -> Option<u8> {
    let entries = fs::read_dir(PIPE_NAMESPACE).ok()?;
    let names: Vec<String> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    first_discord_pipe(names.iter().map(String::as_str))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_the_lowest_discord_pipe() {
        assert_eq!(
            first_discord_pipe(["mojo.1", "discord-ipc-3", "discord-ipc-1"]),
            Some(1)
        );
    }

    #[test]
    fn ignores_names_that_are_not_discord_ipc_pipes() {
        assert_eq!(
            first_discord_pipe([
                "discord-ipc-10",
                "discord-ipc-x",
                "discord-ipc-",
                "xdiscord-ipc-0"
            ]),
            None
        );
        assert_eq!(first_discord_pipe([]), None);
    }
}
