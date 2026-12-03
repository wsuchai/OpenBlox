//! Everything that talks to Roblox. These are undocumented web APIs that can change:
//! keep all of it here, behind `RobloxApi`, and log status codes clearly.

pub mod fps;
pub mod http;
pub mod launch_uri;
pub mod player;
pub mod servers;

use async_trait::async_trait;

use crate::secret::Cookie;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct User {
    pub id: i64,
    pub name: String,
    pub display_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthOutcome {
    Valid(User),
    /// 401: cookie expired or logged out.
    Expired,
}

#[derive(Debug, thiserror::Error)]
pub enum RobloxError {
    #[error("refusing to send cookie to non-Roblox host {0}")]
    ForeignHost(String),
    #[error("unexpected response {status} from {endpoint}")]
    Status { endpoint: &'static str, status: u16 },
    #[error("network: {0}")]
    Network(String),
    #[error("bad response from {0}")]
    Parse(&'static str),
    #[error("{0}")]
    Rejected(String),
}

/// A one-time game ticket. Debug never prints it.
pub struct Ticket(pub(crate) String);

impl std::fmt::Debug for Ticket {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Ticket([redacted])")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Presence {
    Offline,
    Online,
    InGame,
    /// Studio, invisible, or not reported: never act on it.
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Server {
    pub job_id: String,
    pub playing: u32,
    pub max_players: u32,
    pub ping: Option<u32>,
}

#[async_trait]
pub trait RobloxApi: Send + Sync {
    async fn authenticated(&self, cookie: &Cookie) -> Result<AuthOutcome, RobloxError>;
    async fn ticket(&self, cookie: &Cookie) -> Result<Ticket, RobloxError>;
    async fn presence(&self, cookie: &Cookie, user_id: i64) -> Result<Presence, RobloxError>;
    async fn public_servers(&self, place_id: u64) -> Result<Vec<Server>, RobloxError>;
    /// Opens the VIP link as this account (which also redeems it) and reads the server's access code.
    async fn private_access_code(
        &self,
        cookie: &Cookie,
        place_id: u64,
        link_code: &str,
    ) -> Result<Option<String>, RobloxError>;
    /// A `roblox.com/share?code=…&type=Server` code → (place ID, privateServerLinkCode).
    async fn resolve_share_link(
        &self,
        cookie: &Cookie,
        code: &str,
    ) -> Result<(u64, String), RobloxError>;
    /// Public lookup, no cookie. `None` when no such user.
    async fn user(&self, query: &launch_uri::UserQuery) -> Result<Option<User>, RobloxError>;
}

pub fn is_roblox_host(host: &str) -> bool {
    host == "roblox.com" || host.ends_with(".roblox.com")
}

#[cfg(test)]
pub mod mock {
    use std::collections::HashMap;

    use super::*;

    /// Maps cookie value → outcome. Unknown cookies are a network error.
    #[derive(Default)]
    pub struct MockRoblox(
        pub HashMap<String, AuthOutcome>,
        pub std::sync::Mutex<HashMap<i64, Presence>>,
    );

    impl MockRoblox {
        pub fn set_presence(&self, user_id: i64, p: Presence) {
            self.1.lock().unwrap().insert(user_id, p);
        }
        pub fn valid(mut self, cookie: &str, id: i64, name: &str) -> Self {
            self.0.insert(
                cookie.into(),
                AuthOutcome::Valid(User {
                    id,
                    name: name.into(),
                    display_name: name.into(),
                }),
            );
            self
        }
        pub fn expired(mut self, cookie: &str) -> Self {
            self.0.insert(cookie.into(), AuthOutcome::Expired);
            self
        }
    }

    #[async_trait]
    impl RobloxApi for MockRoblox {
        async fn authenticated(&self, cookie: &Cookie) -> Result<AuthOutcome, RobloxError> {
            self.0
                .get(cookie.expose())
                .cloned()
                .ok_or_else(|| RobloxError::Network("mock: unknown".into()))
        }
        async fn ticket(&self, cookie: &Cookie) -> Result<Ticket, RobloxError> {
            match self.0.get(cookie.expose()) {
                Some(AuthOutcome::Valid(u)) => Ok(Ticket(format!("ticket-{}", u.id))),
                _ => Err(RobloxError::Status {
                    endpoint: "ticket",
                    status: 401,
                }),
            }
        }
        async fn presence(&self, _cookie: &Cookie, user_id: i64) -> Result<Presence, RobloxError> {
            Ok(self
                .1
                .lock()
                .unwrap()
                .get(&user_id)
                .copied()
                .unwrap_or(Presence::InGame))
        }
        async fn public_servers(&self, _place_id: u64) -> Result<Vec<Server>, RobloxError> {
            Ok(vec![])
        }
        async fn private_access_code(
            &self,
            _cookie: &Cookie,
            _place_id: u64,
            _link_code: &str,
        ) -> Result<Option<String>, RobloxError> {
            Ok(None)
        }
        async fn resolve_share_link(
            &self,
            _cookie: &Cookie,
            _code: &str,
        ) -> Result<(u64, String), RobloxError> {
            Ok((1, "link".into()))
        }
        async fn user(&self, _query: &launch_uri::UserQuery) -> Result<Option<User>, RobloxError> {
            Ok(None)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_check() {
        assert!(is_roblox_host("users.roblox.com"));
        assert!(is_roblox_host("roblox.com"));
        assert!(!is_roblox_host("roblox.com.evil.io"));
        assert!(!is_roblox_host("evilroblox.com"));
    }
}
