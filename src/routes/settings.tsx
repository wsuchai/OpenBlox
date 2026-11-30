import { createFileRoute } from '@tanstack/react-router'
import { Plus, Trash2 } from 'lucide-react'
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
import type { GamePreset, Settings } from '@/lib/types'
import { checkForUpdate } from '@/lib/updater'
import { cn } from '@/lib/utils'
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
          <Section title="Games" description="Pick these in the launch bar.">
            <GamesEditor games={draft.games} onChange={(games) => set({ games })} />
          </Section>

          <Section title="Launch speed">
            <QueuePicker
              delay={draft.launch_delay_secs}
              concurrent={draft.max_concurrent}
              onChange={(launch_delay_secs, max_concurrent) => set({ launch_delay_secs, max_concurrent })}
            />
          </Section>

          <Section title="Windows">
            <LayoutPicker
              grid={draft.windows.grid}
              cell={draft.windows.cell}
              onChange={(grid, cell) => set({ windows: { ...draft.windows, grid, cell } })}
            />
            <SwitchRow
              id="arrange"
              label="Arrange automatically"
              hint="When a client opens or closes."
              checked={draft.windows.auto_arrange}
              onChange={(v) => set({ windows: { ...draft.windows, auto_arrange: v } })}
            />
          </Section>

          <Section title="Rejoin">
            <SwitchRow
              id="rejoin"
              label="Auto rejoin"
              hint="Relaunch clients that crash or leave the game."
              checked={draft.auto_rejoin}
              onChange={(v) => set({ auto_rejoin: v })}
            />
          </Section>

          <Section title="Performance">
            <TextRow
              id="fps"
              label="FPS cap"
              hint="Sets Max Frame Rate. Applies on next launch."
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
              hint="Frees memory; may stutter briefly."
              checked={draft.ram_trim.enabled}
              onChange={(v) => set({ ram_trim: { ...draft.ram_trim, enabled: v } })}
            />
            {draft.ram_trim.enabled && (
              <SliderRow
                label="Trim every"
                unit="s"
                min={30}
                max={600}
                value={draft.ram_trim.interval_secs}
                onChange={(v) => set({ ram_trim: { ...draft.ram_trim, interval_secs: v } })}
              />
            )}
          </Section>

          <Section title="App">
            <SwitchRow
              id="tray"
              label="Close to tray"
              checked={draft.minimize_to_tray}
              onChange={(v) => set({ minimize_to_tray: v })}
            />
            <div className="flex items-center justify-between gap-4">
              <Label>Version {version ?? 'dev'}</Label>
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

          <Section title="Advanced">
            <SwitchRow
              id="protocol"
              label="Launch via roblox-player: links"
              hint="Keep off so other launchers can't take the lock."
              checked={draft.launch_via_protocol}
              onChange={(v) => set({ launch_via_protocol: v })}
            />
            <div className="flex flex-col gap-2">
              <Label htmlFor="player">RobloxPlayerBeta.exe</Label>
              <Input
                id="player"
                spellCheck={false}
                placeholder={draft.last_player_path ?? 'Auto-detect'}
                value={draft.player_path ?? ''}
                onChange={(e) => set({ player_path: e.target.value.trim() || null })}
                disabled={draft.launch_via_protocol}
              />
            </div>
          </Section>
        </div>
      </div>
    </>
  )
}

function GamesEditor({ games, onChange }: { games: GamePreset[]; onChange: (games: GamePreset[]) => void }) {
  const update = (i: number, patch: Partial<GamePreset>) =>
    onChange(games.map((g, j) => (j === i ? { ...g, ...patch } : g)))

  return (
    <div className="flex flex-col gap-2">
      {games.length === 0 && <p className="text-xs text-muted-foreground">No games yet.</p>}
      {games.map((g, i) => (
        <div key={i} className="flex items-center gap-2">
          <Input
            aria-label="Game name"
            placeholder="Name, e.g. Blox Fruits"
            value={g.name}
            onChange={(e) => update(i, { name: e.target.value })}
          />
          <Input
            aria-label="Place ID"
            className="w-40 shrink-0"
            inputMode="numeric"
            placeholder="Place ID"
            value={g.place_id ? String(g.place_id) : ''}
            onChange={(e) => {
              const digits = e.target.value.replace(/\D/g, '')
              update(i, { place_id: digits ? Number(digits) : 0 })
            }}
          />
          <Button
            size="icon"
            variant="ghost"
            aria-label={`Remove ${g.name || 'game'}`}
            onClick={() => onChange(games.filter((_, j) => j !== i))}
          >
            <Trash2 />
          </Button>
        </div>
      ))}
      <Button
        className="self-start"
        size="sm"
        variant="outline"
        onClick={() => onChange([...games, { name: '', place_id: 0 }])}
      >
        <Plus />
        Add game
      </Button>
    </div>
  )
}

const QUEUE_PRESETS = [
  { name: 'Safe', hint: 'Slow PC', delay: 15, concurrent: 5 },
  { name: 'Balanced', hint: 'Most PCs', delay: 8, concurrent: 10 },
  { name: 'Fast', hint: 'Strong PC', delay: 3, concurrent: 20 },
] as const

function QueuePicker({
  delay,
  concurrent,
  onChange,
}: {
  delay: number
  concurrent: number
  onChange: (delay: number, concurrent: number) => void
}) {
  const preset = QUEUE_PRESETS.find((p) => p.delay === delay && p.concurrent === concurrent)
  const [custom, setCustom] = useState(!preset)
  const selected = custom ? 'custom' : preset?.name

  return (
    <div className="flex flex-col gap-4">
      <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
        {QUEUE_PRESETS.map((p) => (
          <ChoiceCard
            key={p.name}
            label={p.name}
            detail={`every ${p.delay}s · max ${p.concurrent}`}
            hint={p.hint}
            selected={selected === p.name}
            onSelect={() => {
              setCustom(false)
              onChange(p.delay, p.concurrent)
            }}
          />
        ))}
        <ChoiceCard
          label="Custom"
          detail={custom ? `every ${delay}s · max ${concurrent}` : 'set your own'}
          hint="Your own"
          selected={selected === 'custom'}
          onSelect={() => setCustom(true)}
        />
      </div>
      {custom && (
        <>
          <SliderRow
            label="Delay between launches"
            unit="s"
            min={1}
            max={60}
            value={delay}
            onChange={(v) => onChange(v, concurrent)}
          />
          <SliderRow
            label="Max concurrent clients"
            min={1}
            max={40}
            value={concurrent}
            onChange={(v) => onChange(delay, v)}
          />
        </>
      )}
    </div>
  )
}

function ChoiceCard(props: { label: string; detail: string; hint: string; selected: boolean; onSelect: () => void }) {
  return (
    <button
      type="button"
      aria-pressed={props.selected}
      onClick={props.onSelect}
      className={cn(
        'flex flex-col gap-1 rounded-lg border p-3 text-left transition-colors hover:bg-accent/50 focus-visible:ring-[3px] focus-visible:ring-ring/50 focus-visible:outline-none',
        props.selected ? 'border-primary bg-accent/40' : 'border-border',
      )}
    >
      <div className="text-sm font-medium">{props.label}</div>
      <div className="text-xs tabular-nums">{props.detail}</div>
      <div className="text-xs text-muted-foreground">{props.hint}</div>
    </button>
  )
}

const LAYOUT_PRESETS = [
  { name: 'Large', grid: '2x2', cell: '960x540' },
  { name: 'Medium', grid: '3x3', cell: '640x360' },
  { name: 'Small', grid: '4x3', cell: '480x270' },
] as const

// Previews are drawn on a 1920x1080 screen.
const SCREEN = { w: 1920, h: 1080 }

function parsePair(s: string): [number, number] | null {
  const m = s.trim().match(/^(\d+)\s*[xX]\s*(\d+)$/)
  if (!m) return null
  const a = Number(m[1])
  const b = Number(m[2])
  return a >= 1 && b >= 1 ? [a, b] : null
}

function LayoutPicker({
  grid,
  cell,
  onChange,
}: {
  grid: string
  cell: string
  onChange: (grid: string, cell: string) => void
}) {
  const preset = LAYOUT_PRESETS.find((p) => p.grid === grid && p.cell === cell)
  const [custom, setCustom] = useState(!preset)
  const selected = custom ? 'custom' : preset?.name

  return (
    <div className="flex flex-col gap-3">
      <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
        {LAYOUT_PRESETS.map((p) => (
          <LayoutCard
            key={p.name}
            label={p.name}
            detail={`${p.grid} · ${p.cell}`}
            grid={p.grid}
            cell={p.cell}
            selected={selected === p.name}
            onSelect={() => {
              setCustom(false)
              onChange(p.grid, p.cell)
            }}
          />
        ))}
        <LayoutCard
          label="Custom"
          detail={custom ? `${grid} · ${cell}` : 'your own size'}
          grid={grid}
          cell={cell}
          selected={selected === 'custom'}
          onSelect={() => setCustom(true)}
        />
      </div>
      {custom && (
        <>
          <TextRow id="grid" label="Grid (columns x rows)" value={grid} onChange={(v) => onChange(v, cell)} />
          <TextRow id="cell" label="Window size (w x h)" value={cell} onChange={(v) => onChange(grid, v)} />
        </>
      )}
    </div>
  )
}

function LayoutCard(props: {
  label: string
  detail: string
  grid: string
  cell: string
  selected: boolean
  onSelect: () => void
}) {
  const g = parsePair(props.grid)
  const c = parsePair(props.cell)
  const slots: { x: number; y: number; w: number; h: number }[] = []
  if (g && c) {
    const [cols, rows] = g
    const [w, h] = c
    for (let r = 0; r < rows; r++) {
      for (let col = 0; col < cols; col++) {
        const x = col * w
        const y = r * h
        if (x < SCREEN.w && y < SCREEN.h) slots.push({ x, y, w: Math.min(w, SCREEN.w - x), h: Math.min(h, SCREEN.h - y) })
      }
    }
  }

  return (
    <button
      type="button"
      aria-pressed={props.selected}
      onClick={props.onSelect}
      className={cn(
        'flex flex-col gap-2 rounded-lg border p-2 text-left transition-colors hover:bg-accent/50 focus-visible:ring-[3px] focus-visible:ring-ring/50 focus-visible:outline-none',
        props.selected ? 'border-primary bg-accent/40' : 'border-border',
      )}
    >
      <svg viewBox={`0 0 ${SCREEN.w} ${SCREEN.h}`} className="aspect-video w-full rounded-sm bg-muted" aria-hidden>
        {slots.map((s, i) => (
          <rect
            key={i}
            x={s.x + 12}
            y={s.y + 12}
            width={Math.max(0, s.w - 24)}
            height={Math.max(0, s.h - 24)}
            rx={16}
            className={props.selected ? 'fill-primary/70' : 'fill-muted-foreground/40'}
          />
        ))}
        {slots.length === 0 && (
          <text x={SCREEN.w / 2} y={SCREEN.h / 2 + 60} textAnchor="middle" fontSize={180} className="fill-muted-foreground">
            ?
          </text>
        )}
      </svg>
      <div>
        <div className="text-sm font-medium">{props.label}</div>
        <div className="truncate text-xs text-muted-foreground tabular-nums">{props.detail}</div>
      </div>
    </button>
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

function Section({ title, description, children }: { title: string; description?: string; children: React.ReactNode }) {
  return (
    <Card className="shadow-none">
      <CardHeader>
        <CardTitle className="text-sm">{title}</CardTitle>
        {description && <CardDescription>{description}</CardDescription>}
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
  hint?: string
  checked: boolean
  onChange: (v: boolean) => void
  disabled?: boolean
}) {
  return (
    <div className="flex items-center justify-between gap-4">
      <div className={props.disabled ? 'text-muted-foreground' : undefined}>
        <Label htmlFor={props.id}>{props.label}</Label>
        {props.hint && <p className="text-xs text-muted-foreground">{props.hint}</p>}
      </div>
      <Switch id={props.id} checked={props.checked} onCheckedChange={props.onChange} disabled={props.disabled} />
    </div>
  )
}
