use crate::discord::{client::ClientEvent, ipc::DiscordUser};

/// What the GUI knows about Discord: whether the desktop client is running
/// and, once the IPC client is wired in, the state of its connection.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum DiscordStatus {
    #[default]
    Offline,
    Running {
        pipe: u8,
    },
    Connecting {
        pipe: u8,
    },
    Connected {
        user: DiscordUser,
        pipe: u8,
    },
    Error {
        code: Option<u32>,
        message: String,
    },
}

/// The client's live session, as its events report it. It outlives an Error
/// status: Discord rejecting one SET_ACTIVITY does not close the session.
#[derive(Debug, Clone, PartialEq)]
pub struct OpenSession {
    pub user: DiscordUser,
    pub pipe: u8,
}

impl DiscordStatus {
    pub fn from_pipe(pipe: Option<u8>) -> Self {
        match pipe {
            Some(pipe) => Self::Running { pipe },
            None => Self::Offline,
        }
    }

    /// The word on the sidebar badge.
    pub fn label(&self) -> &'static str {
        match self {
            Self::Offline => "Offline",
            Self::Running { .. } => "Running",
            Self::Connecting { .. } => "Connecting",
            Self::Connected { .. } => "Connected",
            Self::Error { .. } => "Error",
        }
    }

    pub fn status_bar_text(&self) -> String {
        match self {
            Self::Connected { user, .. } => {
                format!("Discord · Connected as {}", user.display_name())
            }
            Self::Error {
                code: Some(code), ..
            } => format!("Discord · Error {code}"),
            _ => format!("Discord · {}", self.label()),
        }
    }

    /// Applies the periodic pipe listing. A live connection wins over it: the
    /// client notices Discord closing the pipe on its own, while the listing
    /// can miss a Discord that is running.
    pub fn with_detection(self, pipe: Option<u8>) -> Self {
        match (self, pipe) {
            (status @ (Self::Connecting { .. } | Self::Connected { .. }), _) => status,
            (_, None) => Self::Offline,
            (status @ Self::Error { .. }, _) => status,
            (Self::Offline | Self::Running { .. }, pipe) => Self::from_pipe(pipe),
        }
    }

    pub fn apply_client_event(self, event: &ClientEvent) -> Self {
        match event {
            ClientEvent::Connecting { pipe } => Self::Connecting { pipe: *pipe },
            ClientEvent::Connected { user, pipe, .. } => Self::Connected {
                user: user.clone(),
                pipe: *pipe,
            },
            ClientEvent::Disconnected => match self {
                Self::Connected { pipe, .. }
                | Self::Connecting { pipe }
                | Self::Running { pipe } => Self::Running { pipe },
                Self::Offline | Self::Error { .. } => Self::Offline,
            },
            ClientEvent::Error { code, message } => Self::Error {
                code: *code,
                message: message.clone(),
            },
            ClientEvent::Updated { .. } | ClientEvent::Queued { .. } => self,
        }
    }

    /// A successful send after a rejected one proves the session still works.
    pub fn after_update(self, session: Option<&OpenSession>) -> Self {
        match (self, session) {
            (Self::Error { .. }, Some(session)) => Self::Connected {
                user: session.user.clone(),
                pipe: session.pipe,
            },
            (status, _) => status,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::SystemTime;

    fn user(global_name: Option<&str>) -> DiscordUser {
        DiscordUser {
            id: "200000000000000002".to_string(),
            username: "tarnished_01".to_string(),
            global_name: global_name.map(str::to_string),
            avatar: None,
        }
    }

    fn connected() -> DiscordStatus {
        DiscordStatus::Connected {
            user: user(Some("Tarnished")),
            pipe: 0,
        }
    }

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

    #[test]
    fn labels_and_status_bar_texts() {
        let connecting = DiscordStatus::Connecting { pipe: 0 };
        let error = DiscordStatus::Error {
            code: Some(4000),
            message: "Invalid client id".to_string(),
        };
        let error_without_code = DiscordStatus::Error {
            code: None,
            message: "boom".to_string(),
        };

        assert_eq!(connecting.label(), "Connecting");
        assert_eq!(connecting.status_bar_text(), "Discord · Connecting");
        assert_eq!(connected().label(), "Connected");
        assert_eq!(
            connected().status_bar_text(),
            "Discord · Connected as Tarnished"
        );
        assert_eq!(error.label(), "Error");
        assert_eq!(error.status_bar_text(), "Discord · Error 4000");
        assert_eq!(error_without_code.status_bar_text(), "Discord · Error");
    }

    #[test]
    fn status_bar_falls_back_to_the_username() {
        let status = DiscordStatus::Connected {
            user: user(None),
            pipe: 0,
        };

        assert_eq!(
            status.status_bar_text(),
            "Discord · Connected as tarnished_01"
        );
    }

    #[test]
    fn detection_keeps_a_live_connection() {
        let connecting = DiscordStatus::Connecting { pipe: 0 };
        let error = DiscordStatus::Error {
            code: None,
            message: "boom".to_string(),
        };

        assert_eq!(connected().with_detection(Some(1)), connected());
        assert_eq!(connecting.clone().with_detection(Some(1)), connecting);
        assert_eq!(error.clone().with_detection(Some(0)), error);
        assert_eq!(
            DiscordStatus::Offline.with_detection(Some(2)),
            DiscordStatus::Running { pipe: 2 }
        );
        assert_eq!(
            DiscordStatus::Running { pipe: 2 }.with_detection(None),
            DiscordStatus::Offline
        );
    }

    #[test]
    fn a_live_connection_outlasts_a_pipe_listing_that_misses_discord() {
        let connecting = DiscordStatus::Connecting { pipe: 0 };

        assert_eq!(connected().with_detection(None), connected());
        assert_eq!(
            connecting.with_detection(None),
            DiscordStatus::Connecting { pipe: 0 }
        );
    }

    #[test]
    fn error_clears_when_discord_quits() {
        let error = DiscordStatus::Error {
            code: Some(4000),
            message: "Invalid client id".to_string(),
        };

        assert_eq!(error.with_detection(None), DiscordStatus::Offline);
    }

    fn open_session() -> OpenSession {
        OpenSession {
            user: user(Some("Tarnished")),
            pipe: 0,
        }
    }

    fn rejected() -> DiscordStatus {
        DiscordStatus::Error {
            code: Some(4002),
            message: "child \"buttons\" fails".to_string(),
        }
    }

    #[test]
    fn update_after_a_rejection_restores_connected() {
        let session = open_session();

        let status = rejected().after_update(Some(&session));

        assert_eq!(status, connected());
    }

    #[test]
    fn update_without_an_open_session_changes_nothing() {
        assert_eq!(rejected().after_update(None), rejected());
        assert_eq!(
            DiscordStatus::Running { pipe: 0 }.after_update(None),
            DiscordStatus::Running { pipe: 0 }
        );
        assert_eq!(connected().after_update(Some(&open_session())), connected());
    }

    #[test]
    fn client_events_drive_the_status() {
        let at = SystemTime::UNIX_EPOCH;

        let status =
            DiscordStatus::Offline.apply_client_event(&ClientEvent::Connecting { pipe: 1 });
        assert_eq!(status, DiscordStatus::Connecting { pipe: 1 });

        let status = status.apply_client_event(&ClientEvent::Connected {
            user: user(Some("Tarnished")),
            pipe: 1,
            at,
        });
        assert_eq!(
            status,
            DiscordStatus::Connected {
                user: user(Some("Tarnished")),
                pipe: 1
            }
        );

        let unchanged = status
            .clone()
            .apply_client_event(&ClientEvent::Updated { at });
        assert_eq!(unchanged, status);
        let unchanged = status.clone().apply_client_event(&ClientEvent::Queued {
            send_in: std::time::Duration::from_secs(3),
        });
        assert_eq!(unchanged, status);

        let status = status.apply_client_event(&ClientEvent::Disconnected);
        assert_eq!(status, DiscordStatus::Running { pipe: 1 });
        let status = status.apply_client_event(&ClientEvent::Error {
            code: Some(4000),
            message: "Invalid client id".to_string(),
        });
        assert_eq!(
            status,
            DiscordStatus::Error {
                code: Some(4000),
                message: "Invalid client id".to_string()
            }
        );
        let status = status.apply_client_event(&ClientEvent::Disconnected);
        assert_eq!(status, DiscordStatus::Offline);
    }
}
