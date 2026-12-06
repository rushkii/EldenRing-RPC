/// What the GUI knows about Discord until the IPC client (Part 2) exists:
/// only whether the desktop client is running.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum DiscordStatus {
    #[default]
    Offline,
    Running {
        pipe: u8,
    },
}

impl DiscordStatus {
    pub fn from_pipe(pipe: Option<u8>) -> Self {
        match pipe {
            Some(pipe) => Self::Running { pipe },
            None => Self::Offline,
        }
    }

    /// The word on the sidebar badge.
    pub fn label(self) -> &'static str {
        match self {
            Self::Offline => "Offline",
            Self::Running { .. } => "Running",
        }
    }

    pub fn status_bar_text(self) -> String {
        format!("Discord · {}", self.label())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_pipe_means_offline() {
        let status = DiscordStatus::from_pipe(None);

        assert_eq!(status, DiscordStatus::Offline);
        assert_eq!(status.label(), "Offline");
        assert_eq!(status.status_bar_text(), "Discord · Offline");
    }

    #[test]
    fn a_pipe_means_running() {
        let status = DiscordStatus::from_pipe(Some(0));

        assert_eq!(status, DiscordStatus::Running { pipe: 0 });
        assert_eq!(status.label(), "Running");
        assert_eq!(status.status_bar_text(), "Discord · Running");
    }
}
