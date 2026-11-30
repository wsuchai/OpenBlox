//! Smart Server: choose a public server that fits every account we are about to send.

use super::Server;

/// Servers with at least `slots` free places, best first: known low ping, then fewer players.
pub fn rank(mut servers: Vec<Server>, slots: u32) -> Vec<Server> {
    servers.retain(|s| s.max_players.saturating_sub(s.playing) >= slots.max(1));
    servers.sort_by_key(|s| (s.ping.is_none(), s.ping.unwrap_or(u32::MAX), s.playing));
    servers
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(id: &str, playing: u32, max: u32, ping: Option<u32>) -> Server {
        Server {
            job_id: id.into(),
            playing,
            max_players: max,
            ping,
        }
    }

    #[test]
    fn prefers_low_ping_then_emptier_and_needs_room() {
        let servers = vec![
            s("full-ish", 9, 10, Some(20)), // only 1 slot free
            s("slow", 1, 10, Some(200)),
            s("fast-busy", 6, 10, Some(40)),
            s("fast-quiet", 2, 10, Some(40)),
            s("no-ping", 0, 10, None),
        ];
        let ids: Vec<String> = rank(servers, 3).into_iter().map(|s| s.job_id).collect();
        assert_eq!(ids, vec!["fast-quiet", "fast-busy", "slow", "no-ping"]);
    }

    #[test]
    fn nothing_fits() {
        assert!(rank(vec![s("a", 10, 10, Some(1))], 1).is_empty());
    }
}
