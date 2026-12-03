import { LayoutGrid, Play, Power, Radar, Square } from 'lucide-react'
import { useEffect, useState } from 'react'
import { toast } from 'sonner'

import { findGame, GameInput } from '@/components/game-input'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Progress } from '@/components/ui/progress'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Switch } from '@/components/ui/switch'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { accounts, useAccounts } from '@/lib/accounts-store'
import { api, errorMessage, SETTINGS_SAVED } from '@/lib/api'
import { buildTarget, isShareLink, parsePlace } from '@/lib/target'
import type { GamePreset, LaunchTarget, Settings } from '@/lib/types'

type Mode = 'game' | 'vip' | 'follow'
const FOLLOW_KEY = 'openblox:follow'

export function LaunchBar() {
  const { selected, queue, accounts: list } = useAccounts()
  const [place, setPlace] = useState('')
  const [jobId, setJobId] = useState('')
  const [mode, setMode] = useState<Mode>('game')
  const [vip, setVip] = useState('')
  const [follow, setFollow] = useState('')
  const [busy, setBusy] = useState(false)
  const [games, setGames] = useState<GamePreset[]>([])
  const [multi, setMulti] = useState<{ enabled: boolean; active: boolean } | null>(null)
  const [finding, setFinding] = useState(false)

  useEffect(() => {
    api.getSettings().then(
      (s) => {
        const saved = s.games.find((g) => g.place_id === s.place_id)
        setPlace(saved?.name ?? (s.place_id ? String(s.place_id) : ''))
        if (s.private_server_link) {
          setVip(s.private_server_link)
          setMode('vip')
        }
        setJobId(s.job_id ?? '')
        setGames(s.games)
      },
      () => {},
    )
    setFollow(localStorage.getItem(FOLLOW_KEY) ?? '')
    api.getMultiInstance().then(setMulti, () => {})
    const onSaved = (e: Event) => setGames((e as CustomEvent<Settings>).detail.games)
    window.addEventListener(SETTINGS_SAVED, onSaved)
    return () => window.removeEventListener(SETTINGS_SAVED, onSaved)
  }, [])

  // A saved game's name stands for its Place ID.
  const placeInput = findGame(place, games)?.place_id.toString() ?? place

  const queueActive = queue !== null && queue.done < queue.total
  const running = list.filter((a) => a.runState === 'running' || a.runState === 'launching').length

  /** What to launch in the current mode, resolving share links and usernames on the way. */
  async function target(): Promise<LaunchTarget> {
    if (mode === 'follow') {
      const user = await api.lookupUser(follow)
      localStorage.setItem(FOLLOW_KEY, follow.trim())
      toast.info(`Following ${user.displayName} (@${user.name})`)
      return { kind: 'follow', userId: user.id }
    }
    if (mode === 'vip') {
      const link = vip.trim()
      if (!link) throw new Error('Paste a VIP server link')
      if (isShareLink(link)) {
        const r = await api.resolveShareLink([...selected][0], link)
        return { kind: 'private', placeId: r.placeId, linkCode: r.linkCode }
      }
      const p = parsePlace(link)
      if (!p?.linkCode) throw new Error('Not a VIP server link: use roblox.com/share?code=… or a link with privateServerLinkCode=')
      return { kind: 'private', placeId: p.placeId, linkCode: p.linkCode }
    }
    const t = buildTarget(placeInput, jobId)
    if ('error' in t) throw new Error(t.error)
    return t
  }

  async function launch() {
    setBusy(true)
    try {
      const t = await target()
      if (t.kind !== 'follow') {
        // Remember the target for next time.
        const s = await api.getSettings()
        await api.saveSettings({
          ...s,
          place_id: t.placeId,
          job_id: t.kind === 'job' ? t.jobId : null,
          private_server_link: t.kind !== 'private' ? null : mode === 'vip' ? vip.trim() : placeInput.trim(),
        })
      }
      const n = await api.launchAccounts([...selected], t)
      if (n === 0) toast.info('Those accounts are already queued or running')
    } catch (e) {
      toast.error(errorMessage(e))
    } finally {
      setBusy(false)
      // Launch retries the multi-instance lock; reflect whether it is held now.
      api.getMultiInstance().then(setMulti, () => {})
    }
  }

  async function toggleMulti(enabled: boolean) {
    try {
      const r = await api.setMultiInstance(enabled)
      setMulti({ enabled, active: enabled && r.ok })
      if (enabled && r.roblox_running) toast.warning('Roblox, or another launcher, already holds the single-instance lock. Close Roblox and other launchers, then turn this on again.')
    } catch (e) {
      toast.error(errorMessage(e))
    }
  }

  async function findServer() {
    const p = parsePlace(placeInput)
    if (!p) {
      toast.error('Enter a Place ID first')
      return
    }
    setFinding(true)
    try {
      const s = await api.findServer(p.placeId, Math.max(1, selected.size))
      setJobId(s.jobId)
      toast.success(`Server ${s.playing}/${s.maxPlayers} players${s.ping !== null ? `, ${s.ping} ms` : ''}`)
    } catch (e) {
      toast.error(errorMessage(e))
    } finally {
      setFinding(false)
    }
  }

  async function arrange() {
    try {
      const r = await api.arrangeWindows()
      if (r.arranged < r.running) toast.info(`Arranged ${r.arranged} of ${r.running} windows (others not shown yet)`)
    } catch (e) {
      toast.error(errorMessage(e))
    }
  }

  async function closeAll() {
    try {
      const { killed } = await api.closeAllRoblox()
      toast.success(killed ? `Closed ${killed} Roblox ${killed === 1 ? 'client' : 'clients'}` : 'No Roblox clients were open')
      accounts.refresh()
    } catch (e) {
      toast.error(errorMessage(e))
    }
  }

  const pct = queue && queue.total > 0 ? Math.round((queue.done / queue.total) * 100) : 0
  const multiWarn = multi?.enabled && !multi.active

  return (
    <footer className="@container flex shrink-0 flex-col gap-2 border-t bg-background px-6 py-3">
      <div className="flex flex-wrap items-center gap-2">
        <Select value={mode} onValueChange={(v) => setMode(v as Mode)}>
          <SelectTrigger size="sm" className="w-24" aria-label="Join mode">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value="game">Game</SelectItem>
            <SelectItem value="vip">VIP</SelectItem>
            <SelectItem value="follow">Follow</SelectItem>
          </SelectContent>
        </Select>
        {mode === 'game' && (
          <>
            <GameInput
              className="min-w-44 flex-[3]"
              value={place}
              onChange={(v) => {
                if (findGame(v, games)) setJobId('')
                setPlace(v)
              }}
              games={games}
            />
            <Input
              aria-label="Job ID"
              className="h-8 min-w-28 flex-[2]"
              placeholder="Job ID"
              value={jobId}
              onChange={(e) => setJobId(e.target.value)}
            />
            <Tooltip>
              <TooltipTrigger asChild>
                <Button size="sm" variant="outline" onClick={findServer} disabled={finding} aria-label="Find server">
                  <Radar className={finding ? 'animate-pulse' : undefined} />
                </Button>
              </TooltipTrigger>
              <TooltipContent>Smart server: low ping, few players, room for every selected account</TooltipContent>
            </Tooltip>
          </>
        )}
        {mode === 'vip' && (
          <Input
            aria-label="VIP server link"
            className="h-8 min-w-44 flex-[5]"
            placeholder="Paste a VIP server link"
            value={vip}
            spellCheck={false}
            onChange={(e) => setVip(e.target.value)}
          />
        )}
        {mode === 'follow' && (
          <Input
            aria-label="User to follow"
            className="h-8 min-w-44 flex-[5]"
            placeholder="Friend’s username, user ID or profile link"
            value={follow}
            spellCheck={false}
            onChange={(e) => setFollow(e.target.value)}
          />
        )}
        <Tooltip>
          <TooltipTrigger asChild>
            <div className="ml-1 flex items-center gap-2">
              <Switch
                id="multi"
                checked={multi?.enabled ?? false}
                onCheckedChange={toggleMulti}
                disabled={multi === null}
              />
              <Label htmlFor="multi" className={multiWarn ? 'text-status-warn' : undefined}>
                Multi{multiWarn ? ' [!]' : ''}
              </Label>
            </div>
          </TooltipTrigger>
          <TooltipContent>
            {multiWarn
              ? 'On, but not active: Roblox or another launcher (e.g. weblauncher) holds the lock. Close them and toggle again.'
              : 'Hold Roblox’s single-instance lock so several clients can run.'}
          </TooltipContent>
        </Tooltip>
      </div>

      <div className="flex flex-wrap items-center gap-x-3 gap-y-2">
        <div className="flex min-w-48 flex-1 items-center gap-3 text-xs text-muted-foreground">
          <Progress value={pct} className="h-1 flex-1" />
          <span className="shrink-0 tabular-nums">
            {queue && queue.total > 0 ? `queue ${queue.done}/${queue.total}` : 'queue idle'} · {running} running
          </span>
        </div>
        <div className="ml-auto flex shrink-0 items-center gap-2">
          <Button size="sm" variant="outline" onClick={arrange} disabled={running === 0} aria-label="Arrange" title="Arrange windows">
            <LayoutGrid />
            <span className="hidden @2xl:inline">Arrange</span>
          </Button>
          <Button size="sm" variant="outline" onClick={closeAll} aria-label="Close all" title="Close all Roblox clients">
            <Power />
            <span className="hidden @2xl:inline">Close all</span>
          </Button>
          <Button size="sm" variant="outline" onClick={() => api.stopQueue()} disabled={!queueActive} aria-label="Stop" title="Stop the queue">
            <Square />
            <span className="hidden @2xl:inline">Stop</span>
          </Button>
          <Button size="sm" onClick={launch} disabled={selected.size === 0 || busy}>
            <Play />
            Launch{selected.size ? ` ${selected.size}` : ''}
          </Button>
        </div>
      </div>
    </footer>
  )
}
