import { Play, Power, Square } from 'lucide-react'
import { useEffect, useState } from 'react'
import { toast } from 'sonner'

import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Progress } from '@/components/ui/progress'
import { Switch } from '@/components/ui/switch'
import { Tooltip, TooltipContent, TooltipTrigger } from '@/components/ui/tooltip'
import { accounts, useAccounts } from '@/lib/accounts-store'
import { api, errorMessage } from '@/lib/api'
import { buildTarget } from '@/lib/target'

export function LaunchBar() {
  const { selected, queue, accounts: list } = useAccounts()
  const [place, setPlace] = useState('')
  const [jobId, setJobId] = useState('')
  const [multi, setMulti] = useState<{ enabled: boolean; active: boolean } | null>(null)

  useEffect(() => {
    api.getSettings().then(
      (s) => {
        setPlace(s.private_server_link ?? (s.place_id ? String(s.place_id) : ''))
        setJobId(s.job_id ?? '')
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
    }
  }

  async function toggleMulti(enabled: boolean) {
    try {
      const r = await api.setMultiInstance(enabled)
      setMulti({ enabled, active: enabled && r.ok })
      if (enabled && r.roblox_running) toast.warning('Roblox is already open. Close every Roblox window, then turn this on again.')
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
    <footer className="flex shrink-0 flex-col gap-2 border-t bg-background px-6 py-3">
      <div className="flex flex-wrap items-center gap-2">
        <Input
          aria-label="Place ID or game link"
          className="h-8 w-64"
          placeholder="Place ID or game / private server link"
          value={place}
          onChange={(e) => setPlace(e.target.value)}
        />
        <Input
          aria-label="Job ID"
          className="h-8 w-56"
          placeholder="Job ID (optional)"
          value={jobId}
          onChange={(e) => setJobId(e.target.value)}
        />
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
              ? 'On, but not active: Roblox was already open. Close it and toggle again.'
              : 'Hold Roblox’s single-instance lock so several clients can run.'}
          </TooltipContent>
        </Tooltip>

        <div className="ml-auto flex items-center gap-2">
          <Button size="sm" variant="outline" onClick={closeAll}>
            <Power />
            Close all
          </Button>
          <Button size="sm" variant="outline" onClick={() => api.stopQueue()} disabled={!queueActive}>
            <Square />
            Stop
          </Button>
          <Button size="sm" onClick={launch} disabled={selected.size === 0}>
            <Play />
            Launch{selected.size ? ` ${selected.size}` : ''}
          </Button>
        </div>
      </div>

      <div className="flex items-center gap-3 text-xs text-muted-foreground">
        <Progress value={pct} className="h-1 flex-1" />
        <span className="w-48 text-right tabular-nums">
          {queue && queue.total > 0 ? `queue ${queue.done}/${queue.total}` : 'queue idle'} · {running} running
        </span>
      </div>
    </footer>
  )
}
