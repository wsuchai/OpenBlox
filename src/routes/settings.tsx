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

export const Route = createFileRoute('/settings')({ component: SettingsPage })

function SettingsPage() {
  const [saved, setSaved] = useState<Settings | null>(null)
  const [draft, setDraft] = useState<Settings | null>(null)
  const [saving, setSaving] = useState(false)
  const [loadError, setLoadError] = useState<string | null>(null)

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
            <SwitchRow
              id="multi"
              label="Multi-instance"
              hint="Hold Roblox's single-instance lock so several clients can run."
              checked={draft.multi_instance}
              onChange={(v) => set({ multi_instance: v })}
            />
          </Section>

          <Section title="Quality of life" description="Coming in v2.">
            <SwitchRow
              id="rejoin"
              label="Auto rejoin"
              hint="Requeue a client that crashes or leaves the game."
              checked={draft.auto_rejoin}
              onChange={(v) => set({ auto_rejoin: v })}
              disabled
            />
            <SwitchRow
              id="arrange"
              label="Arrange windows"
              hint={`Grid ${draft.windows.grid}, cell ${draft.windows.cell}.`}
              checked={draft.windows.auto_arrange}
              onChange={(v) => set({ windows: { ...draft.windows, auto_arrange: v } })}
              disabled
            />
            <SwitchRow
              id="ram"
              label="Trim RAM"
              hint={`Every ${draft.ram_trim.interval_secs}s.`}
              checked={draft.ram_trim.enabled}
              onChange={(v) => set({ ram_trim: { ...draft.ram_trim, enabled: v } })}
              disabled
            />
            <div className="flex items-center justify-between gap-4">
              <Label htmlFor="fps" className="text-muted-foreground">
                FPS cap
              </Label>
              <Input
                id="fps"
                className="w-28"
                placeholder="off"
                inputMode="numeric"
                value={draft.fps_cap ?? ''}
                onChange={(e) => {
                  const n = Number.parseInt(e.target.value, 10)
                  set({ fps_cap: Number.isNaN(n) ? null : n })
                }}
                disabled
              />
            </div>
          </Section>
        </div>
      </div>
    </>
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
