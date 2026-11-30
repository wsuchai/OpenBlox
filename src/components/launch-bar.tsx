import { LayoutGrid, Play, Power, Radar, Square } from 'lucide-react'
import { useEffect, useState } from 'react'
import { toast } from 'sonner'

import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Progress } from '@/components/ui/progress'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { Switch } from '@/components/ui/switch'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { accounts, useAccounts } from '@/lib/accounts-store'
import { api, errorMessage } from '@/lib/api'
import { buildTarget, parsePlace } from '@/lib/target'
import type { GamePreset } from '@/lib/types'

export function LaunchBar() {
  const { selected, queue, accounts: list } = useAccounts()
  const [place, setPlace] = useState('')
  const [jobId, setJobId] = useState('')
  const [games, setGames] = useState<GamePreset[]>([])
  const [multi, setMulti] = useState<{ enabled: boolean; active: boolean } | null>(null)
  const [finding, setFinding] = useState(false)

  useEffect(() => {
    api.getSettings().then(
      (s) => {
        setPlace(s.private_server_link ?? (s.place_id ? String(s.place_id) : ''))
        setJobId(s.job_id ?? '')
        setGames(s.games)
      },
      () => {},
    )
    api.getMultiInstance().then(setMulti, () => {})
  }, [])

  const queueActive = queue !== null && queue.done < queue.total
  const running = list.filter((a) => a.runState === 'running' || a.runState === 'launching').length

  async function launch() {
    const target = buildTarget(place, jobId)
    if ('error' in target) {
      toast.error(target.error)
      return
    }
    try {
      // Remember the target for next time.
      const s = await api.getSettings()
      await api.saveSettings({
        ...s,
        place_id: target.placeId,
        job_id: target.kind === 'job' ? target.jobId : null,
        private_server_link: target.kind === 'private' ? place.trim() : null,
      })
      const n = await api.launchAccounts([...selected], target)
      if (n === 0) toast.info('Those accounts are already queued or running')
    } catch (e) {
      toast.error(errorMessage(e))
    } finally {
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
    const p = parsePlace(place)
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

  function pickGame(name: string) {
    const game = games.find((g) => g.name === name)
    if (!game) return
    setPlace(String(game.place_id))
    setJobId('')
  }

  const pickedGame = games.find((g) => place.trim() === String(g.place_id))?.name ?? ''

  const pct = queue && queue.total > 0 ? Math.round((queue.done / queue.total) * 100) : 0
  const multiWarn = multi?.enabled && !multi.active

  return (
    <footer className="@container flex shrink-0 flex-col gap-2 border-t bg-background px-6 py-3">
      <div className="flex flex-wrap items-center gap-2">
        {games.length > 0 && (
          <Select value={pickedGame} onValueChange={pickGame}>
            <SelectTrigger size="sm" className="w-40 shrink-0" aria-label="Game">
              <SelectValue placeholder="Pick a game" />
            </SelectTrigger>
            <SelectContent>
              {games.map((g) => (
                <SelectItem key={g.name} value={g.name}>
                  {g.name}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
        )}
        <Input
          aria-label="Place ID or game link"
          className="h-8 min-w-36 flex-[3]"
          placeholder="Place ID or game link"
          value={place}
          onChange={(e) => setPlace(e.target.value)}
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
          <Button size="sm" onClick={launch} disabled={selected.size === 0}>
            <Play />
            Launch{selected.size ? ` ${selected.size}` : ''}
          </Button>
        </div>
      </div>
    </footer>
  )
}
