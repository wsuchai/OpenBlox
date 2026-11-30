//! M0 spike: prove a cookie can launch Roblox, and that two clients can run at once.
//! Throwaway. Deleted after M0; findings go to docs/spike-notes.md.
//!
//! Cookies are read from spike/cookies.txt (gitignored), one per line.

mod roblox;
mod win;

use std::time::Duration;

use anyhow::{bail, Context, Result};
use roblox::{Cookie, Target};

const USAGE: &str = "\
usage:
  hive-spike check
  hive-spike probe
  hive-spike launch <placeId> [--job <jobId>] [--delay <secs>] [--no-event]";

#[tokio::main]
async fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first() else { bail!(USAGE) };
    let cookies = load_cookies()?;
    let client = roblox::Client::new()?;

    match cmd.as_str() {
        "check" => {
            for (i, c) in cookies.iter().enumerate() {
                match client.authenticated(c).await {
                    Ok(Some(u)) => println!("#{i}: valid  id={} name={} display={}", u.id, u.name, u.display_name),
                    Ok(None) => println!("#{i}: expired (401)"),
                    Err(e) => println!("#{i}: error  {e:#}"),
                }
            }
        }
        "probe" => {
            // Answers open question 3: how does each account's ticket request fail?
            for (i, c) in cookies.iter().enumerate() {
                let report = client.probe_ticket(c).await;
                println!("#{i}: {report}");
            }
        }
        "launch" => {
            let place_id: u64 = args.get(1).context(USAGE)?.parse().context("placeId must be a number")?;
            let job_id = flag(&args, "--job");
            let delay: u64 = flag(&args, "--delay").map(|s| s.parse()).transpose()?.unwrap_or(8);
            let target = match job_id {
                Some(job_id) => Target::Job { place_id, job_id },
                None => Target::Place { place_id },
            };

            let guard = win::SingletonGuard::acquire(!args.iter().any(|a| a == "--no-event"))?;
            if guard.roblox_already_running {
                bail!("Roblox is already running. Close every Roblox window, then try again.");
            }
            println!("holding singleton objects: {:?}", guard.held);

            for (i, c) in cookies.iter().enumerate() {
                if i > 0 {
                    println!("waiting {delay}s");
                    tokio::time::sleep(Duration::from_secs(delay)).await;
                }
                let ticket = client.ticket(c).await.with_context(|| format!("#{i}: ticket"))?;
                let uri = roblox::launch_uri(&ticket, &target, roblox::browser_tracker_id(), now_ms());
                println!("#{i}: launching {}", roblox::redact_uri(&uri));
                win::open_uri(&uri)?;
            }

            println!("all launched. Press Enter to release the singleton objects and exit.");
            let mut s = String::new();
            std::io::stdin().read_line(&mut s)?;
            drop(guard);
        }
        _ => bail!(USAGE),
    }
    Ok(())
}

fn load_cookies() -> Result<Vec<Cookie>> {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("cookies.txt");
    let text = std::fs::read_to_string(&path)
        .with_context(|| format!("put one cookie per line in {}", path.display()))?;
    let cookies: Vec<Cookie> = text.lines().filter_map(Cookie::parse).collect();
    if cookies.is_empty() {
        bail!("{} has no cookies", path.display());
    }
    Ok(cookies)
}

fn flag(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

fn now_ms() -> u128 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis()
}
