// Mirrors the Rust DTOs in src-tauri/src/store/models.rs. Keep in sync.

export type Status = 'unknown' | 'valid' | 'expired' | 'banned' | 'error'
export type RunState = 'idle' | 'queued' | 'launching' | 'running' | 'crashed'

export type AccountDto = {
  id: number
  userId: number
  username: string
  displayName: string
  alias: string | null
  group: string | null
  status: Status
  runState: RunState
  lastChecked: number | null
}

export type LaunchTarget =
  | { kind: 'place'; placeId: number }
  | { kind: 'job'; placeId: number; jobId: string }
  | { kind: 'private'; placeId: number; linkCode: string }
  | { kind: 'follow'; userId: number }

export type RobloxUser = { id: number; name: string; displayName: string }

export type GamePreset = { name: string; place_id: number }

export type Settings = {
  place_id: number
  private_server_link: string | null
  job_id: string | null
  launch_delay_secs: number
  max_concurrent: number
  multi_instance: boolean
  auto_rejoin: boolean
  fps_cap: number | null
  windows: { auto_arrange: boolean; grid: string; cell: string }
  ram_trim: { enabled: boolean; interval_secs: number }
  singleton_names: string[]
  minimize_to_tray: boolean
  player_path: string | null
  last_player_path: string | null
  launch_via_protocol: boolean
  games: GamePreset[]
}

export type Server = { jobId: string; playing: number; maxPlayers: number; ping: number | null }

export type AddResult = {
  added: number
  updated: number
  failed: { line: number; reason: string }[]
}

// Events (Rust → UI)
export type AccountStatusEvent = { id: number; status: Status; lastChecked: number | null }
export type RunStateEvent = { id: number; runState: RunState; pid?: number | null }
export type QueueProgressEvent = { done: number; total: number; running: number }
export type AppErrorEvent = { message: string; accountId?: number | null }
