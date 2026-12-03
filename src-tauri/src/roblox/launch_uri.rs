//! `roblox-player:` URI, the same link roblox.com's Play button opens.
//! Format follows open-source launchers (e.g. Roblox Account Manager); verified in the M0 spike.

use rand::Rng;
use serde::Deserialize;

use super::Ticket;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum LaunchTarget {
    #[serde(rename_all = "camelCase")]
    Place { place_id: u64 },
    #[serde(rename_all = "camelCase")]
    Job { place_id: u64, job_id: String },
    /// VIP server by its `privateServerLinkCode`. `access_code` is looked up per account at launch.
    #[serde(rename_all = "camelCase")]
    Private {
        place_id: u64,
        link_code: String,
        #[serde(skip)]
        access_code: Option<String>,
    },
    /// Join whatever game this user is in.
    #[serde(rename_all = "camelCase")]
    Follow { user_id: i64 },
}

/// A user typed as an ID, a profile link, or a username.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UserQuery {
    Id(i64),
    Name(String),
}

/// 10 to 12 digits, new per launch.
pub fn browser_tracker_id() -> u64 {
    let mut rng = rand::thread_rng();
    let digits = rng.gen_range(10..=12);
    rng.gen_range(10u64.pow(digits - 1)..10u64.pow(digits))
}

fn place_launcher_url(target: &LaunchTarget, bid: u64) -> String {
    const BASE: &str = "https://assetgame.roblox.com/game/PlaceLauncher.ashx";
    match target {
        LaunchTarget::Place { place_id } => format!(
            "{BASE}?request=RequestGame&browserTrackerId={bid}&placeId={place_id}&isPlayTogetherGame=false"
        ),
        LaunchTarget::Job { place_id, job_id } => format!(
            "{BASE}?request=RequestGameJob&browserTrackerId={bid}&placeId={place_id}&gameId={}&isPlayTogetherGame=false",
            urlencoding::encode(job_id)
        ),
        LaunchTarget::Private {
            place_id,
            link_code,
            access_code,
        } => {
            let access = access_code
                .as_deref()
                .map(|a| format!("&accessCode={}", urlencoding::encode(a)))
                .unwrap_or_default();
            format!(
                "{BASE}?request=RequestPrivateGame&browserTrackerId={bid}&placeId={place_id}{access}&linkCode={}",
                urlencoding::encode(link_code)
            )
        }
        LaunchTarget::Follow { user_id } => format!(
            "{BASE}?request=RequestFollowUser&browserTrackerId={bid}&userId={user_id}&isPlayTogetherGame=false"
        ),
    }
}

pub fn build(ticket: &Ticket, target: &LaunchTarget, bid: u64, launch_ms: i64) -> String {
    format!(
        "roblox-player:1+launchmode:play+gameinfo:{}+launchtime:{launch_ms}+placelauncherurl:{}+browsertrackerid:{bid}+robloxLocale:en_us+gameLocale:en_us+channel:",
        ticket.0,
        urlencoding::encode(&place_launcher_url(target, bid)),
    )
}

/// Parses what a user types: a Place ID, a game URL, or a private-server share link.
pub fn parse_place_input(input: &str) -> Option<(u64, Option<String>)> {
    let s = input.trim();
    if let Ok(id) = s.parse::<u64>() {
        return Some((id, None));
    }
    let after = s.split("/games/").nth(1)?;
    let id: u64 = after
        .split(|c: char| !c.is_ascii_digit())
        .next()?
        .parse()
        .ok()?;
    let link_code = s
        .split(['?', '&'])
        .find_map(|kv| kv.strip_prefix("privateServerLinkCode="))
        .map(str::to_owned);
    Some((id, link_code))
}

fn query_param<'a>(s: &'a str, key: &str) -> Option<&'a str> {
    s.split(['?', '&', '#'])
        .find_map(|kv| kv.strip_prefix(key)?.strip_prefix('='))
        .filter(|v| !v.is_empty())
}

/// The code in a share link (`roblox.com/share?code=…&type=Server`), Roblox's newer VIP link.
pub fn parse_share_code(input: &str) -> Option<String> {
    let s = input.trim();
    if !s.contains("roblox.com/share") {
        return None;
    }
    if query_param(s, "type").is_some_and(|t| !t.eq_ignore_ascii_case("Server")) {
        return None;
    }
    query_param(s, "code").map(str::to_owned)
}

/// A user ID, a `roblox.com/users/<id>/profile` link, or a username.
pub fn parse_user_input(input: &str) -> Option<UserQuery> {
    let s = input.trim().trim_start_matches('@');
    if let Ok(id) = s.parse::<i64>() {
        return (id > 0).then_some(UserQuery::Id(id));
    }
    if let Some(after) = s.split("/users/").nth(1) {
        let id = after
            .split(|c: char| !c.is_ascii_digit())
            .next()?
            .parse()
            .ok()?;
        return Some(UserQuery::Id(id));
    }
    let valid =
        (3..=20).contains(&s.len()) && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    valid.then(|| UserQuery::Name(s.to_owned()))
}

/// The access code on a game page opened with `?privateServerLinkCode=`:
/// `Roblox.GameLauncher.joinPrivateGame(<placeId>, '<accessCode>', ...)`.
pub fn find_access_code(html: &str) -> Option<String> {
    let rest = html.split("joinPrivateGame(").nth(1)?;
    let code = rest.split('\'').nth(1)?;
    let ok = code.len() == 36 && code.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
    ok.then(|| code.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t() -> Ticket {
        Ticket("T".into())
    }

    #[test]
    fn place_uri_matches_spike() {
        let uri = build(
            &t(),
            &LaunchTarget::Place { place_id: 42 },
            1234567890,
            1700000000000,
        );
        assert_eq!(
            uri,
            "roblox-player:1+launchmode:play+gameinfo:T+launchtime:1700000000000+placelauncherurl:\
             https%3A%2F%2Fassetgame.roblox.com%2Fgame%2FPlaceLauncher.ashx%3Frequest%3DRequestGame\
             %26browserTrackerId%3D1234567890%26placeId%3D42%26isPlayTogetherGame%3Dfalse\
             +browsertrackerid:1234567890+robloxLocale:en_us+gameLocale:en_us+channel:"
        );
    }

    #[test]
    fn job_uri() {
        let uri = build(
            &t(),
            &LaunchTarget::Job {
                place_id: 42,
                job_id: "abc-123".into(),
            },
            1234567890,
            1,
        );
        assert!(uri.contains("request%3DRequestGameJob"));
        assert!(uri.contains("gameId%3Dabc-123"));
    }

    #[test]
    fn private_uri_with_and_without_access_code() {
        let mut target = LaunchTarget::Private {
            place_id: 42,
            link_code: "987".into(),
            access_code: None,
        };
        let uri = build(&t(), &target, 1234567890, 1);
        assert!(uri.contains("request%3DRequestPrivateGame"));
        assert!(uri.contains("placeId%3D42%26linkCode%3D987"));
        if let LaunchTarget::Private { access_code, .. } = &mut target {
            *access_code = Some("aaaa-bb".into());
        }
        let uri = build(&t(), &target, 1234567890, 1);
        assert!(uri.contains("placeId%3D42%26accessCode%3Daaaa-bb%26linkCode%3D987"));
    }

    #[test]
    fn follow_uri() {
        let uri = build(&t(), &LaunchTarget::Follow { user_id: 77 }, 1234567890, 1);
        assert!(uri.contains("request%3DRequestFollowUser"));
        assert!(uri.contains("userId%3D77%26"));
    }

    #[test]
    fn private_and_follow_json_from_ui() {
        let t: LaunchTarget = serde_json::from_str(
            r#"{"kind":"private","placeId":5,"linkCode":"c","accessCode":"ignored"}"#,
        )
        .unwrap();
        assert_eq!(
            t,
            LaunchTarget::Private {
                place_id: 5,
                link_code: "c".into(),
                access_code: None
            }
        );
        let t: LaunchTarget = serde_json::from_str(r#"{"kind":"follow","userId":9}"#).unwrap();
        assert_eq!(t, LaunchTarget::Follow { user_id: 9 });
    }

    #[test]
    fn parses_share_links() {
        assert_eq!(
            parse_share_code("https://www.roblox.com/share?code=abc123&type=Server"),
            Some("abc123".into())
        );
        assert_eq!(
            parse_share_code(" https://www.roblox.com/share?type=Server&code=x9 "),
            Some("x9".into())
        );
        assert_eq!(
            parse_share_code("https://www.roblox.com/share?code=abc&type=ExperienceDetails"),
            None
        );
        assert_eq!(parse_share_code("https://www.roblox.com/games/1"), None);
    }

    #[test]
    fn parses_user_inputs() {
        assert_eq!(parse_user_input(" 156 "), Some(UserQuery::Id(156)));
        assert_eq!(
            parse_user_input("https://www.roblox.com/users/156/profile"),
            Some(UserQuery::Id(156))
        );
        assert_eq!(
            parse_user_input("@Builder_Man"),
            Some(UserQuery::Name("Builder_Man".into()))
        );
        assert_eq!(parse_user_input("no spaces allowed"), None);
        assert_eq!(parse_user_input("ab"), None);
        assert_eq!(parse_user_input("0"), None);
    }

    #[test]
    fn finds_access_code() {
        let html = "x Roblox.GameLauncher.joinPrivateGame(42, '0a1b2c3d-0000-1111-2222-333344445555', '987') y";
        assert_eq!(
            find_access_code(html),
            Some("0a1b2c3d-0000-1111-2222-333344445555".into())
        );
        assert_eq!(find_access_code("<html></html>"), None);
        assert_eq!(find_access_code("joinPrivateGame(42, 'not-a-code')"), None);
    }

    #[test]
    fn bid_has_10_to_12_digits() {
        for _ in 0..1000 {
            let n = browser_tracker_id().to_string().len();
            assert!((10..=12).contains(&n));
        }
    }

    #[test]
    fn target_json_from_ui() {
        let t: LaunchTarget =
            serde_json::from_str(r#"{"kind":"job","placeId":5,"jobId":"x"}"#).unwrap();
        assert_eq!(
            t,
            LaunchTarget::Job {
                place_id: 5,
                job_id: "x".into()
            }
        );
    }

    #[test]
    fn parses_place_inputs() {
        assert_eq!(parse_place_input(" 920587237 "), Some((920587237, None)));
        assert_eq!(
            parse_place_input("https://www.roblox.com/games/920587237/Adopt-Me"),
            Some((920587237, None))
        );
        assert_eq!(
            parse_place_input("https://www.roblox.com/games/920587237/x?privateServerLinkCode=987"),
            Some((920587237, Some("987".into())))
        );
        assert_eq!(parse_place_input("nope"), None);
    }
}
