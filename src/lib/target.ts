import type { LaunchTarget } from './types'

/** Mirrors `parse_place_input` in src-tauri/src/roblox/launch_uri.rs. */
export function parsePlace(input: string): { placeId: number; linkCode: string | null } | null {
  const s = input.trim()
  if (/^\d+$/.test(s)) return { placeId: Number(s), linkCode: null }
  const m = s.match(/\/games\/(\d+)/)
  if (!m) return null
  const code = s.match(/[?&]privateServerLinkCode=([^&#]+)/)
  return { placeId: Number(m[1]), linkCode: code ? decodeURIComponent(code[1]) : null }
}

export function buildTarget(place: string, jobId: string): LaunchTarget | { error: string } {
  const p = parsePlace(place)
  if (!p) return { error: 'Enter a Place ID or a roblox.com/games/… link' }
  const job = jobId.trim()
  if (job) return { kind: 'job', placeId: p.placeId, jobId: job }
  if (p.linkCode) return { kind: 'private', placeId: p.placeId, linkCode: p.linkCode }
  return { kind: 'place', placeId: p.placeId }
}

/** Roblox's newer VIP link, `roblox.com/share?code=…&type=Server`; resolved by the backend. */
export function isShareLink(input: string): boolean {
  return /roblox\.com\/share/i.test(input)
}
