use async_trait::async_trait;
use reqwest::{header, Method, StatusCode, Url};

use super::{is_roblox_host, AuthOutcome, RobloxApi, RobloxError, Ticket, User};
use crate::secret::Cookie;

const AUTHENTICATED: &str = "https://users.roblox.com/v1/users/authenticated";
const TICKET: &str = "https://auth.roblox.com/v1/authentication-ticket";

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
}
