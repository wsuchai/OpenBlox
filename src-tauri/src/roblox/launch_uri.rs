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
    /// Share-link code. Unverified: Roblox may also need the resolved accessCode (spec open question 1).
    #[serde(rename_all = "camelCase")]
    Private { place_id: u64, link_code: String },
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
        LaunchTarget::Private { place_id, link_code } => format!(
            "{BASE}?request=RequestPrivateGame&browserTrackerId={bid}&placeId={place_id}&linkCode={}",
            urlencoding::encode(link_code)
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
