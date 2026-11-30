import { createFileRoute } from '@tanstack/react-router'
import { useEffect, useState } from 'react'
import { toast } from 'sonner'

import { PageHeader } from '@/components/page-header'
import { Button } from '@/components/ui/button'
import { Card, CardContent, CardDescription, CardHeader, CardTitle } from '@/components/ui/card'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Slider } from '@/components/ui/slider'
import { Switch } from '@/components/ui/switch'
import { api, errorMessage } from '@/lib/api'
import type { Settings } from '@/lib/types'
import { checkForUpdate } from '@/lib/updater'
import { useAppVersion } from '@/lib/use-version'

export const Route = createFileRoute('/settings')({ component: SettingsPage })

function SettingsPage() {
  const [saved, setSaved] = useState<Settings | null>(null)
  const [draft, setDraft] = useState<Settings | null>(null)
  const [saving, setSaving] = useState(false)
  const [loadError, setLoadError] = useState<string | null>(null)
  const [checking, setChecking] = useState(false)
  const version = useAppVersion()

  useEffect(() => {
    api.getSettings().then(
      (s) => {
        setSaved(s)
        setDraft(s)
      },
      (e) => setLoadError(errorMessage(e)),
    )
  }, [])

  if (!draft || !saved) {
    return (
      <>
        <PageHeader title="Settings" />
        <p className={loadError ? 'p-6 text-destructive' : 'p-6 text-muted-foreground'}>
          {loadError ? `[x] ${loadError}` : 'loading…'}
        </p>
      </>
    )
  }

  const dirty = JSON.stringify(draft) !== JSON.stringify(saved)
  const set = (patch: Partial<Settings>) => setDraft({ ...draft, ...patch })

  async function save() {
    if (!draft) return
    setSaving(true)
    try {
      const s = await api.saveSettings(draft)
      setSaved(s)
      setDraft(s)
      toast.success('Settings saved')
    } catch (e) {
      toast.error(errorMessage(e))
    } finally {
      setSaving(false)
    }
  }

  return (
    <>
      <PageHeader title="Settings">
        <Button variant="outline" size="sm" disabled={!dirty || saving} onClick={() => setDraft(saved)}>
          Reset
        </Button>
        <Button size="sm" disabled={!dirty || saving} onClick={save}>
          Save
        </Button>
      </PageHeader>

      <div className="flex-1 overflow-y-auto">
        <div className="mx-auto flex max-w-2xl flex-col gap-6 p-6">
          <Section title="Launch queue" description="How the queue opens accounts.">
            <SliderRow
              label="Delay between launches"
              unit="s"
              min={1}
              max={60}
              value={draft.launch_delay_secs}
              onChange={(v) => set({ launch_delay_secs: v })}
            />
            <SliderRow
              label="Max concurrent clients"
              min={1}
              max={40}
              value={draft.max_concurrent}
              onChange={(v) => set({ max_concurrent: v })}
            />
            <p className="text-xs text-muted-foreground">Multi-instance is switched from the launch bar.</p>
          </Section>

          <Section title="Roblox player" description="How OpenBlox starts each client.">
            <SwitchRow
              id="protocol"
              label="Use the roblox-player: link handler"
              hint="Off (recommended): run RobloxPlayerBeta.exe directly, so launchers registered for Roblox links (e.g. weblauncher) are not started and cannot grab the multi-instance lock."
              checked={draft.launch_via_protocol}
              onChange={(v) => set({ launch_via_protocol: v })}
            />
            <div className="flex flex-col gap-2">
              <Label htmlFor="player">RobloxPlayerBeta.exe</Label>
              <Input
                id="player"
                spellCheck={false}
                placeholder={draft.last_player_path ?? 'auto-detect (official install or last running client)'}
                value={draft.player_path ?? ''}
                onChange={(e) => set({ player_path: e.target.value.trim() || null })}
                disabled={draft.launch_via_protocol}
              />
              <p className="text-xs text-muted-foreground">
                Leave empty to auto-detect.{draft.last_player_path ? ` Last seen: ${draft.last_player_path}` : ''}
              </p>
            </div>
          </Section>

          <Section title="Rejoin" description="Keep clients in the game.">
            <SwitchRow
              id="rejoin"
              label="Auto rejoin"
              hint="Requeue a client that crashes, or whose account Roblox reports out of game twice (checked every minute). Backoff 30 s → 10 min, up to 5 tries."
              checked={draft.auto_rejoin}
              onChange={(v) => set({ auto_rejoin: v })}
            />
          </Section>

          <Section title="Windows" description="Grid layout for Roblox windows OpenBlox started.">
            <SwitchRow
              id="arrange"
              label="Arrange automatically"
              hint="Re-arrange whenever a client starts or exits. The Arrange button in the launch bar does it once."
              checked={draft.windows.auto_arrange}
              onChange={(v) => set({ windows: { ...draft.windows, auto_arrange: v } })}
            />
            <TextRow
              id="grid"
              label="Grid (columns x rows)"
              value={draft.windows.grid}
              onChange={(v) => set({ windows: { ...draft.windows, grid: v } })}
            />
            <TextRow
              id="cell"
              label="Window size (w x h)"
              value={draft.windows.cell}
              onChange={(v) => set({ windows: { ...draft.windows, cell: v } })}
            />
          </Section>

          <Section title="Resources" description="Lower CPU and RAM use of running clients.">
            <TextRow
              id="fps"
              label="FPS cap"
              hint="Writes DFIntTaskSchedulerTargetFps to ClientAppSettings.json. Roblox may ignore it; if so, use Max Frame Rate in the game's settings."
              placeholder="off"
              value={draft.fps_cap === null ? '' : String(draft.fps_cap)}
              onChange={(v) => {
                const n = Number.parseInt(v, 10)
                set({ fps_cap: Number.isNaN(n) ? null : n })
              }}
            />
            <SwitchRow
              id="ram"
              label="Trim RAM"
              hint="Periodically empty the working set of each client."
              checked={draft.ram_trim.enabled}
              onChange={(v) => set({ ram_trim: { ...draft.ram_trim, enabled: v } })}
            />
            <SliderRow
              label="Trim every"
              unit="s"
              min={30}
              max={600}
              value={draft.ram_trim.interval_secs}
              onChange={(v) => set({ ram_trim: { ...draft.ram_trim, interval_secs: v } })}
            />
          </Section>

          <Section title="App" description="OpenBlox itself.">
            <SwitchRow
              id="tray"
              label="Close to tray"
              hint="Closing the window keeps OpenBlox running in the tray. Quit from the tray menu."
              checked={draft.minimize_to_tray}
              onChange={(v) => set({ minimize_to_tray: v })}
            />
            <div className="flex items-center justify-between gap-4">
              <div>
                <Label>Version {version ?? 'dev'}</Label>
                <p className="text-xs text-muted-foreground">Updates are checked on startup and installed in place.</p>
              </div>
              <Button
                variant="outline"
                size="sm"
                disabled={checking}
                onClick={async () => {
                  setChecking(true)
                  await checkForUpdate({ quiet: false })
                  setChecking(false)
                }}
              >
                {checking ? 'Checking…' : 'Check for updates'}
              </Button>
            </div>
          </Section>
        </div>
      </div>
    </>
  )
}

function TextRow(props: {
  id: string
  label: string
  hint?: string
  placeholder?: string
  value: string
  onChange: (v: string) => void
}) {
  return (
    <div className="flex items-center justify-between gap-4">
      <div>
        <Label htmlFor={props.id}>{props.label}</Label>
        {props.hint && <p className="text-xs text-muted-foreground">{props.hint}</p>}
      </div>
      <Input
        id={props.id}
        className="w-32 shrink-0"
        placeholder={props.placeholder}
        value={props.value}
        onChange={(e) => props.onChange(e.target.value)}
      />
    </div>
  )
}

function Section({ title, description, children }: { title: string; description: string; children: React.ReactNode }) {
  return (
    <Card className="shadow-none">
      <CardHeader>
        <CardTitle className="text-sm">{title}</CardTitle>
        <CardDescription>{description}</CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col gap-5">{children}</CardContent>
    </Card>
  )
}

function SliderRow(props: {
  label: string
  unit?: string
  min: number
  max: number
  value: number
  onChange: (v: number) => void
}) {
  return (
    <div className="flex flex-col gap-2">
      <div className="flex justify-between">
        <Label>{props.label}</Label>
        <span className="tabular-nums">
          {props.value}
          {props.unit}
        </span>
      </div>
      <Slider
        min={props.min}
        max={props.max}
        step={1}
        value={[props.value]}
        onValueChange={([v]) => props.onChange(v)}
      />
    </div>
  )
}

function SwitchRow(props: {
  id: string
  label: string
  hint: string
  checked: boolean
  onChange: (v: boolean) => void
  disabled?: boolean
}) {
  return (
    <div className="flex items-center justify-between gap-4">
      <div className={props.disabled ? 'text-muted-foreground' : undefined}>
        <Label htmlFor={props.id}>{props.label}</Label>
        <p className="text-xs text-muted-foreground">{props.hint}</p>
      </div>
      <Switch id={props.id} checked={props.checked} onCheckedChange={props.onChange} disabled={props.disabled} />
    </div>
  )
}
