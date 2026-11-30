use std::fmt;

use anyhow::{bail, Context, Result};
use rand::Rng;
use reqwest::{header, Method, StatusCode, Url};

const AUTHENTICATED: &str = "https://users.roblox.com/v1/users/authenticated";
const TICKET: &str = "https://auth.roblox.com/v1/authentication-ticket";

/// A .ROBLOSECURITY value. Never printed.
pub struct Cookie(String);

impl Cookie {
    /// Accepts the raw value, `.ROBLOSECURITY=value`, quoted forms, and surrounding whitespace.
    pub fn parse(line: &str) -> Option<Cookie> {
        let unwrap = |s: &str| -> String {
            let s = s.trim();
            let s = s.strip_suffix(';').unwrap_or(s);
            s.trim().trim_matches(|c| c == '"' || c == '\'').trim().to_owned()
        };
        let s = unwrap(line);
        let s = unwrap(s.strip_prefix(".ROBLOSECURITY=").unwrap_or(&s));
        (!s.is_empty() && !s.starts_with('#')).then(|| Cookie(s.to_owned()))
    }
}

impl fmt::Debug for Cookie {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Cookie([redacted])")
    }
}

/// A one-time authentication ticket. Never printed.
pub struct Ticket(String);

impl fmt::Debug for Ticket {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Ticket([redacted])")
    }
}

pub enum Target {
    Place { place_id: u64 },
    Job { place_id: u64, job_id: String },
}

pub struct User {
    pub id: u64,
    pub name: String,
    pub display_name: String,
}

pub struct Client(reqwest::Client);

impl Client {
    pub fn new() -> Result<Self> {
        Ok(Client(reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).build()?))
    }

    /// The only way a request carrying a cookie is built. Refuses any host outside roblox.com.
    fn request(&self, method: Method, url: &str, cookie: &Cookie) -> Result<reqwest::RequestBuilder> {
        let host = Url::parse(url)?.host_str().unwrap_or_default().to_owned();
        if !is_roblox_host(&host) {
            bail!("refusing to send cookie to {host}");
        }
        Ok(self.0.request(method, url).header(header::COOKIE, format!(".ROBLOSECURITY={}", cookie.0)))
    }

    /// `Ok(None)` means the cookie is expired (401).
    pub async fn authenticated(&self, cookie: &Cookie) -> Result<Option<User>> {
        let res = self.request(Method::GET, AUTHENTICATED, cookie)?.send().await?;
        if res.status() == StatusCode::UNAUTHORIZED {
            return Ok(None);
        }
        let body: serde_json::Value = res.error_for_status()?.json().await?;
        Ok(Some(User {
            id: body["id"].as_u64().context("no id")?,
            name: body["name"].as_str().context("no name")?.to_owned(),
            display_name: body["displayName"].as_str().context("no displayName")?.to_owned(),
        }))
    }

    async fn ticket_request(&self, cookie: &Cookie, csrf: Option<&str>) -> Result<reqwest::Response> {
        let mut req = self
            .request(Method::POST, TICKET, cookie)?
            .header(header::REFERER, "https://www.roblox.com/")
            .header(header::CONTENT_TYPE, "application/json")
            .body("{}");
        if let Some(t) = csrf {
            req = req.header("x-csrf-token", t);
        }
        Ok(req.send().await?)
    }

    /// First POST gets 403 + x-csrf-token; second POST with the token returns the ticket header.
    pub async fn ticket(&self, cookie: &Cookie) -> Result<Ticket> {
        let first = self.ticket_request(cookie, None).await?;
        let csrf = header_str(&first, "x-csrf-token")
            .with_context(|| format!("no x-csrf-token (status {})", first.status()))?;
        let second = self.ticket_request(cookie, Some(&csrf)).await?;
        let status = second.status();
        let ticket = header_str(&second, "rbx-authentication-ticket")
            .with_context(|| format!("no ticket (status {status})"))?;
        Ok(Ticket(ticket))
    }

    /// Status codes and a body excerpt for each step, with no secrets, to tell banned from expired.
    pub async fn probe_ticket(&self, cookie: &Cookie) -> String {
        let auth = match self.request(Method::GET, AUTHENTICATED, cookie) {
            Ok(r) => match r.send().await {
                Ok(r) => r.status().as_u16().to_string(),
                Err(e) => format!("err {e}"),
            },
            Err(e) => format!("err {e}"),
        };
        let first = match self.ticket_request(cookie, None).await {
            Ok(r) => r,
            Err(e) => return format!("authenticated={auth} ticket1=err {e:#}"),
        };
        let csrf = header_str(&first, "x-csrf-token");
        let s1 = first.status().as_u16();
        let Some(csrf) = csrf else {
            return format!("authenticated={auth} ticket1={s1} (no csrf)");
        };
        match self.ticket_request(cookie, Some(&csrf)).await {
            Ok(r) => {
                let s2 = r.status().as_u16();
                let has_ticket = r.headers().contains_key("rbx-authentication-ticket");
                let body = r.text().await.unwrap_or_default();
                let body: String = body.chars().take(200).collect();
                format!("authenticated={auth} ticket1={s1} ticket2={s2} ticket={has_ticket} body={body}")
            }
            Err(e) => format!("authenticated={auth} ticket1={s1} ticket2=err {e:#}"),
        }
    }
}

fn header_str(res: &reqwest::Response, name: &str) -> Option<String> {
    res.headers().get(name)?.to_str().ok().map(str::to_owned)
}

pub fn is_roblox_host(host: &str) -> bool {
    host == "roblox.com" || host.ends_with(".roblox.com")
}

/// 10 to 12 digits, new per launch.
pub fn browser_tracker_id() -> u64 {
    let mut rng = rand::thread_rng();
    let digits = rng.gen_range(10..=12);
    rng.gen_range(10u64.pow(digits - 1)..10u64.pow(digits))
}

pub fn launch_uri(ticket: &Ticket, target: &Target, bid: u64, launch_ms: u128) -> String {
    let place_launcher = match target {
        Target::Place { place_id } => format!(
            "https://assetgame.roblox.com/game/PlaceLauncher.ashx?request=RequestGame&browserTrackerId={bid}&placeId={place_id}&isPlayTogetherGame=false"
        ),
        Target::Job { place_id, job_id } => format!(
            "https://assetgame.roblox.com/game/PlaceLauncher.ashx?request=RequestGameJob&browserTrackerId={bid}&placeId={place_id}&gameId={job_id}&isPlayTogetherGame=false"
        ),
    };
    format!(
        "roblox-player:1+launchmode:play+gameinfo:{}+launchtime:{launch_ms}+placelauncherurl:{}+browsertrackerid:{bid}+robloxLocale:en_us+gameLocale:en_us+channel:",
        ticket.0,
        urlencoding::encode(&place_launcher),
    )
}

/// The URI with the ticket hidden, safe to print.
pub fn redact_uri(uri: &str) -> String {
    match (uri.find("gameinfo:"), uri.find("+launchtime:")) {
        (Some(a), Some(b)) if a < b => format!("{}gameinfo:[redacted]{}", &uri[..a], &uri[b..]),
        _ => "[redacted]".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cookie_forms() {
        for line in ["abc", " abc ", ".ROBLOSECURITY=abc", "\".ROBLOSECURITY=abc\"", ".ROBLOSECURITY=\"abc\";", "'abc'"] {
            assert_eq!(Cookie::parse(line).map(|c| c.0), Some("abc".into()), "{line:?}");
        }
        assert!(Cookie::parse("   ").is_none());
        assert!(Cookie::parse("# comment").is_none());
    }

    #[test]
    fn cookie_and_ticket_debug_are_redacted() {
        assert_eq!(format!("{:?}", Cookie("secret".into())), "Cookie([redacted])");
        assert_eq!(format!("{:?}", Ticket("secret".into())), "Ticket([redacted])");
    }

    #[test]
    fn host_check() {
        assert!(is_roblox_host("users.roblox.com"));
        assert!(is_roblox_host("roblox.com"));
        assert!(!is_roblox_host("roblox.com.evil.io"));
        assert!(!is_roblox_host("evilroblox.com"));
    }

    #[test]
    fn bid_has_10_to_12_digits() {
        for _ in 0..1000 {
            let n = browser_tracker_id().to_string().len();
            assert!((10..=12).contains(&n), "{n}");
        }
    }

    #[test]
    fn builds_place_uri() {
        let uri = launch_uri(&Ticket("T".into()), &Target::Place { place_id: 42 }, 1234567890, 1700000000000);
        assert_eq!(
            uri,
            "roblox-player:1+launchmode:play+gameinfo:T+launchtime:1700000000000+placelauncherurl:\
             https%3A%2F%2Fassetgame.roblox.com%2Fgame%2FPlaceLauncher.ashx%3Frequest%3DRequestGame\
             %26browserTrackerId%3D1234567890%26placeId%3D42%26isPlayTogetherGame%3Dfalse\
             +browsertrackerid:1234567890+robloxLocale:en_us+gameLocale:en_us+channel:"
        );
    }

    #[test]
    fn builds_job_uri() {
        let target = Target::Job { place_id: 42, job_id: "abc-123".into() };
        let uri = launch_uri(&Ticket("T".into()), &target, 1234567890, 1);
        assert!(uri.contains("request%3DRequestGameJob"));
        assert!(uri.contains("gameId%3Dabc-123"));
    }

    #[test]
    fn redacts_ticket() {
        let uri = launch_uri(&Ticket("SECRET".into()), &Target::Place { place_id: 1 }, 1234567890, 5);
        let shown = redact_uri(&uri);
        assert!(!shown.contains("SECRET"));
        assert!(shown.contains("gameinfo:[redacted]+launchtime:5"));
    }
}
