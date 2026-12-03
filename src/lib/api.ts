import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'

import type {
  AccountDto,
  AccountStatusEvent,
  AddResult,
  AppErrorEvent,
  LaunchTarget,
  QueueProgressEvent,
  RobloxUser,
  RunStateEvent,
  Server,
  Settings,
} from './types'

/** Window event fired with the new Settings after every successful save. */
export const SETTINGS_SAVED = 'openblox:settings-saved'

/** Typed wrappers for every Tauri command. Errors arrive as the AppError message string. */
export const api = {
  listAccounts: () => invoke<AccountDto[]>('list_accounts'),
  addAccounts: (cookies: string[], group?: string | null) =>
    invoke<AddResult>('add_accounts', { cookies, group: group ?? null }),
  updateAccount: (id: number, alias: string | null, group: string | null) =>
    invoke<AccountDto>('update_account', { id, alias, group }),
  removeAccounts: (ids: number[]) => invoke<void>('remove_accounts', { ids }),
  checkAccounts: (ids: number[]) => invoke<void>('check_accounts', { ids }),

  getSettings: () => invoke<Settings>('get_settings'),
  saveSettings: async (settings: Settings) => {
    const saved = await invoke<Settings>('save_settings', { settings })
    window.dispatchEvent(new CustomEvent<Settings>(SETTINGS_SAVED, { detail: saved }))
    return saved
  },

  /** Returns how many accounts were queued (already queued/running ones are skipped). */
  launchAccounts: (ids: number[], target: LaunchTarget | null) =>
    invoke<number>('launch_accounts', { ids, target }),
  stopQueue: () => invoke<void>('stop_queue'),
  closeAllRoblox: () => invoke<{ killed: number }>('close_all_roblox'),
  setMultiInstance: (enabled: boolean) =>
    invoke<{ ok: boolean; roblox_running: boolean }>('set_multi_instance', { enabled }),
  getMultiInstance: () => invoke<{ enabled: boolean; active: boolean }>('get_multi_instance'),
  findServer: (placeId: number, slots: number) => invoke<Server>('find_server', { placeId, slots }),
  /** Resolves a roblox.com/share VIP link, as `accountId`. */
  resolveShareLink: (accountId: number, link: string) =>
    invoke<{ placeId: number; linkCode: string }>('resolve_share_link', { accountId, link }),
  lookupUser: (query: string) => invoke<RobloxUser>('lookup_user', { query }),
  arrangeWindows: () => invoke<{ arranged: number; running: number }>('arrange_windows'),
}

type Events = {
  'account:status': AccountStatusEvent
  'account:run-state': RunStateEvent
  'queue:progress': QueueProgressEvent
  'app:error': AppErrorEvent
}

export function on<K extends keyof Events>(event: K, handler: (payload: Events[K]) => void): Promise<UnlistenFn> {
  return listen<Events[K]>(event, (e) => handler(e.payload))
}

export function errorMessage(e: unknown): string {
  return typeof e === 'string' ? e : e instanceof Error ? e.message : String(e)
}
