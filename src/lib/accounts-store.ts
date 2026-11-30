import { useSyncExternalStore } from 'react'

import { api, errorMessage, on } from './api'
import type { AccountDto, QueueProgressEvent } from './types'

type State = {
  accounts: AccountDto[]
  loaded: boolean
  error: string | null
  selected: ReadonlySet<number>
  checking: ReadonlySet<number>
  queue: QueueProgressEvent | null
}

let state: State = {
  accounts: [],
  loaded: false,
  error: null,
  selected: new Set(),
  checking: new Set(),
  queue: null,
}
const listeners = new Set<() => void>()

function set(patch: Partial<State>) {
  state = { ...state, ...patch }
  listeners.forEach((l) => l())
}

function patchAccount(id: number, patch: Partial<AccountDto>) {
  set({ accounts: state.accounts.map((a) => (a.id === id ? { ...a, ...patch } : a)) })
}

export const accounts = {
  async refresh() {
    try {
      const list = await api.listAccounts()
      const ids = new Set(list.map((a) => a.id))
      set({
        accounts: list,
        loaded: true,
        error: null,
        selected: new Set([...state.selected].filter((id) => ids.has(id))),
      })
    } catch (e) {
      set({ loaded: true, error: errorMessage(e) })
    }
  },

  setSelected(ids: Iterable<number>) {
    set({ selected: new Set(ids) })
  },

  async check(ids: number[]) {
    if (ids.length === 0) return
    set({ checking: new Set([...state.checking, ...ids]) })
    await api.checkAccounts(ids)
  },

  async remove(ids: number[]) {
    await api.removeAccounts(ids)
    await accounts.refresh()
  },

  /** Subscribes to Rust events once for the app's lifetime. */
  async listen() {
    await Promise.all([
      on('account:status', (e) => {
        patchAccount(e.id, { status: e.status, lastChecked: e.lastChecked })
        const checking = new Set(state.checking)
        checking.delete(e.id)
        set({ checking })
      }),
      on('account:run-state', (e) => patchAccount(e.id, { runState: e.runState })),
      on('queue:progress', (e) => set({ queue: e })),
    ])
  },
}

export function useAccounts(): State {
  return useSyncExternalStore(
    (l) => {
      listeners.add(l)
      return () => listeners.delete(l)
    },
    () => state,
    () => state,
  )
}
