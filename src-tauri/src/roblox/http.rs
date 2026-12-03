use async_trait::async_trait;
use reqwest::{header, Method, StatusCode, Url};

use super::launch_uri::{self, UserQuery};
use super::{is_roblox_host, AuthOutcome, Presence, RobloxApi, RobloxError, Server, Ticket, User};
use crate::secret::Cookie;

const AUTHENTICATED: &str = "https://users.roblox.com/v1/users/authenticated";
const TICKET: &str = "https://auth.roblox.com/v1/authentication-ticket";
const PRESENCE: &str = "https://presence.roblox.com/v1/presence/users";
const RESOLVE_SHARE: &str = "https://apis.roblox.com/sharelinks/v1/resolve-link";
const USERNAMES: &str = "https://users.roblox.com/v1/usernames/users";

pub struct HttpRoblox(reqwest::Client);

impl HttpRoblox {
    pub fn new() -> reqwest::Result<Self> {
        Ok(HttpRoblox(
            reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .timeout(std::time::Duration::from_secs(15))
                .build()?,
        ))
    }

    /// The only way a request carrying a cookie is built.
    fn request(
        &self,
        method: Method,
        url: &str,
        cookie: &Cookie,
    ) -> Result<reqwest::RequestBuilder, RobloxError> {
        let host = Url::parse(url)
            .ok()
            .and_then(|u| u.host_str().map(str::to_owned))
            .unwrap_or_default();
        if !is_roblox_host(&host) {
            return Err(RobloxError::ForeignHost(host));
        }
        Ok(self.0.request(method, url).header(
            header::COOKIE,
            format!(".ROBLOSECURITY={}", cookie.expose()),
        ))
    }

    async fn ticket_request(
        &self,
        cookie: &Cookie,
        csrf: Option<&str>,
    ) -> Result<reqwest::Response, RobloxError> {
        let mut req = self
            .request(Method::POST, TICKET, cookie)?
            .header(header::REFERER, "https://www.roblox.com/")
            .header(header::CONTENT_TYPE, "application/json")
            .body("{}");
        if let Some(t) = csrf {
            req = req.header("x-csrf-token", t);
        }
        req.send().await.map_err(net)
    }

    /// POST JSON with the cookie. Roblox answers the first write with 403 + x-csrf-token; retry once with it.
    async fn post_json(
        &self,
        url: &str,
        body: &serde_json::Value,
        cookie: &Cookie,
    ) -> Result<reqwest::Response, RobloxError> {
        let build = |csrf: Option<&str>| -> Result<reqwest::RequestBuilder, RobloxError> {
            let mut r = self
                .request(Method::POST, url, cookie)?
                .header(header::REFERER, "https://www.roblox.com/")
                .json(body);
            if let Some(t) = csrf {
                r = r.header("x-csrf-token", t);
            }
            Ok(r)
        };
        let first = build(None)?.send().await.map_err(net)?;
        if first.status() != StatusCode::FORBIDDEN {
            return Ok(first);
        }
        match header_str(&first, "x-csrf-token") {
            Some(t) => build(Some(&t))?.send().await.map_err(net),
            None => Ok(first),
        }
    }
}

fn net(e: reqwest::Error) -> RobloxError {
    // Strip the URL from the message; it never carries secrets here, but keep messages short.
    RobloxError::Network(e.without_url().to_string())
}

fn header_str(res: &reqwest::Response, name: &str) -> Option<String> {
    res.headers().get(name)?.to_str().ok().map(str::to_owned)
}

#[async_trait]
impl RobloxApi for HttpRoblox {
    async fn authenticated(&self, cookie: &Cookie) -> Result<AuthOutcome, RobloxError> {
        let res = self
            .request(Method::GET, AUTHENTICATED, cookie)?
            .send()
            .await
            .map_err(net)?;
        let status = res.status();
        tracing::info!(endpoint = "users/authenticated", status = status.as_u16());
        if status == StatusCode::UNAUTHORIZED {
            return Ok(AuthOutcome::Expired);
        }
        if !status.is_success() {
            return Err(RobloxError::Status {
                endpoint: "users/authenticated",
                status: status.as_u16(),
            });
        }
        let body: serde_json::Value = res
            .json()
            .await
            .map_err(|_| RobloxError::Parse("users/authenticated"))?;
        parse_user(&body)
            .map(AuthOutcome::Valid)
            .ok_or(RobloxError::Parse("users/authenticated"))
    }

    /// First POST returns 403 + x-csrf-token; the second, with the token, returns the ticket header.
    async fn ticket(&self, cookie: &Cookie) -> Result<Ticket, RobloxError> {
        let first = self.ticket_request(cookie, None).await?;
        tracing::info!(
            endpoint = "authentication-ticket",
            step = 1,
            status = first.status().as_u16()
        );
        let csrf = header_str(&first, "x-csrf-token").ok_or(RobloxError::Status {
            endpoint: "authentication-ticket",
            status: first.status().as_u16(),
        })?;
        let second = self.ticket_request(cookie, Some(&csrf)).await?;
        tracing::info!(
            endpoint = "authentication-ticket",
            step = 2,
            status = second.status().as_u16()
        );
        header_str(&second, "rbx-authentication-ticket")
            .map(Ticket)
            .ok_or(RobloxError::Status {
                endpoint: "authentication-ticket",
                status: second.status().as_u16(),
            })
    }

    async fn presence(&self, cookie: &Cookie, user_id: i64) -> Result<Presence, RobloxError> {
        let res = self
            .post_json(
                PRESENCE,
                &serde_json::json!({ "userIds": [user_id] }),
                cookie,
            )
            .await?;
        let status = res.status();
        if !status.is_success() {
            tracing::info!(endpoint = "presence", status = status.as_u16());
            return Err(RobloxError::Status {
                endpoint: "presence",
                status: status.as_u16(),
            });
        }
        let body: serde_json::Value = res
            .json()
            .await
            .map_err(|_| RobloxError::Parse("presence"))?;
        Ok(parse_presence(&body))
    }

    /// Public, no cookie: a separate request that never carries credentials.
    async fn public_servers(&self, place_id: u64) -> Result<Vec<Server>, RobloxError> {
        let url = format!(
            "https://games.roblox.com/v1/games/{place_id}/servers/Public?limit=100&excludeFullGames=true"
        );
        let res = self.0.get(&url).send().await.map_err(net)?;
        let status = res.status();
        tracing::info!(endpoint = "servers", status = status.as_u16());
        if !status.is_success() {
            return Err(RobloxError::Status {
                endpoint: "servers",
                status: status.as_u16(),
            });
        }
        let body: serde_json::Value = res
            .json()
            .await
            .map_err(|_| RobloxError::Parse("servers"))?;
        Ok(parse_servers(&body))
    }
    async fn private_access_code(
        &self,
        cookie: &Cookie,
        place_id: u64,
        link_code: &str,
    ) -> Result<Option<String>, RobloxError> {
        let mut url = format!(
            "https://www.roblox.com/games/{place_id}?privateServerLinkCode={}",
            urlencoding::encode(link_code)
        );
        // The game page redirects to its slug URL; follow a few hops, each through the host check.
        for _ in 0..3 {
            let res = self
                .request(Method::GET, &url, cookie)?
                .send()
                .await
                .map_err(net)?;
            let status = res.status();
            tracing::info!(endpoint = "games page", status = status.as_u16());
            if status.is_redirection() {
                let next = header_str(&res, "location")
                    .and_then(|l| Url::parse(&url).ok()?.join(&l).ok())
                    .ok_or(RobloxError::Parse("games page"))?;
                url = next.to_string();
                continue;
            }
            if !status.is_success() {
                return Err(RobloxError::Status {
                    endpoint: "games page",
                    status: status.as_u16(),
                });
            }
            let html = res.text().await.map_err(net)?;
            return Ok(launch_uri::find_access_code(&html));
        }
        Err(RobloxError::Parse("games page"))
    }

    async fn resolve_share_link(
        &self,
        cookie: &Cookie,
        code: &str,
    ) -> Result<(u64, String), RobloxError> {
        let res = self
            .post_json(
                RESOLVE_SHARE,
                &serde_json::json!({ "linkId": code, "linkType": "Server" }),
                cookie,
            )
            .await?;
        let status = res.status();
        tracing::info!(
            endpoint = "sharelinks/resolve-link",
            status = status.as_u16()
        );
        if !status.is_success() {
            return Err(RobloxError::Status {
                endpoint: "sharelinks/resolve-link",
                status: status.as_u16(),
            });
        }
        let body: serde_json::Value = res
            .json()
            .await
            .map_err(|_| RobloxError::Parse("sharelinks/resolve-link"))?;
        parse_share_invite(&body)
    }

    async fn user(&self, query: &UserQuery) -> Result<Option<User>, RobloxError> {
        let (endpoint, res) = match query {
            UserQuery::Id(id) => (
                "users/{id}",
                self.0
                    .get(format!("https://users.roblox.com/v1/users/{id}"))
                    .send()
                    .await
                    .map_err(net)?,
            ),
            UserQuery::Name(name) => (
                "usernames/users",
                self.0
                    .post(USERNAMES)
                    .json(&serde_json::json!({ "usernames": [name], "excludeBannedUsers": true }))
                    .send()
                    .await
                    .map_err(net)?,
            ),
        };
        let status = res.status();
        tracing::info!(endpoint, status = status.as_u16());
        if status == StatusCode::NOT_FOUND {
            return Ok(None);
        }
        if !status.is_success() {
            return Err(RobloxError::Status {
                endpoint,
                status: status.as_u16(),
            });
        }
        let body: serde_json::Value = res.json().await.map_err(|_| RobloxError::Parse(endpoint))?;
        Ok(match query {
            UserQuery::Id(_) => parse_user(&body),
            UserQuery::Name(_) => parse_user(&body["data"][0]),
        })
    }
}

fn parse_share_invite(body: &serde_json::Value) -> Result<(u64, String), RobloxError> {
    let invite = &body["privateServerInviteData"];
    match invite["status"].as_str() {
        Some("Valid") => {}
        Some("Expired") => return Err(RobloxError::Rejected("this VIP link has expired".into())),
        Some(other) => {
            return Err(RobloxError::Rejected(format!(
                "Roblox says this VIP link is {other}"
            )))
        }
        None => return Err(RobloxError::Rejected("not a VIP server link".into())),
    }
    let place_id = invite["placeId"]
        .as_u64()
        .ok_or(RobloxError::Parse("sharelinks/resolve-link"))?;
    let link_code = invite["linkCode"]
        .as_str()
        .filter(|c| !c.is_empty())
        .ok_or(RobloxError::Parse("sharelinks/resolve-link"))?;
    Ok((place_id, link_code.to_owned()))
}

fn parse_presence(body: &serde_json::Value) -> Presence {
    match body["userPresences"][0]["userPresenceType"].as_i64() {
        Some(0) => Presence::Offline,
        Some(1) => Presence::Online,
        Some(2) => Presence::InGame,
        _ => Presence::Unknown, // studio, invisible, or missing
    }
}

fn parse_servers(body: &serde_json::Value) -> Vec<Server> {
    body["data"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|s| {
                    Some(Server {
                        job_id: s["id"].as_str()?.to_owned(),
                        playing: s["playing"].as_u64().unwrap_or(0) as u32,
                        max_players: s["maxPlayers"].as_u64()? as u32,
                        ping: s["ping"].as_u64().map(|p| p as u32),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn parse_user(body: &serde_json::Value) -> Option<User> {
    Some(User {
        id: body["id"].as_i64()?,
        name: body["name"].as_str()?.to_owned(),
        display_name: body["displayName"].as_str()?.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_authenticated_body() {
        let body = serde_json::json!({"id": 11947305099_i64, "name": "a", "displayName": "A"});
        assert_eq!(
            parse_user(&body),
            Some(User {
                id: 11947305099,
                name: "a".into(),
                display_name: "A".into()
            })
        );
        assert_eq!(parse_user(&serde_json::json!({"id": 1})), None);
    }

    #[test]
    fn parses_share_invites() {
        let ok = serde_json::json!({"privateServerInviteData": {"status": "Valid", "placeId": 42, "linkCode": "987"}});
        assert_eq!(parse_share_invite(&ok).unwrap(), (42, "987".into()));
        let expired = serde_json::json!({"privateServerInviteData": {"status": "Expired"}});
        assert!(parse_share_invite(&expired)
            .unwrap_err()
            .to_string()
            .contains("expired"));
        assert!(parse_share_invite(&serde_json::json!({"experienceInviteData": {}})).is_err());
    }

    #[test]
    fn parses_presence_and_servers() {
        let p = serde_json::json!({"userPresences": [{"userPresenceType": 2}]});
        assert_eq!(parse_presence(&p), Presence::InGame);
        assert_eq!(
            parse_presence(&serde_json::json!({"userPresences": [{"userPresenceType": 4}]})),
            Presence::Unknown
        );
        let s = serde_json::json!({"data": [
            {"id": "a", "playing": 3, "maxPlayers": 10, "ping": 80},
            {"id": "b", "maxPlayers": 10},
            {"playing": 1, "maxPlayers": 10}
        ]});
        let v = parse_servers(&s);
        assert_eq!(v.len(), 2);
        assert_eq!(
            v[1],
            Server {
                job_id: "b".into(),
                playing: 0,
                max_players: 10,
                ping: None
            }
        );
    }
}
