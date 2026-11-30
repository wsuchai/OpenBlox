import { useState } from 'react'
import { toast } from 'sonner'

import { Button } from '@/components/ui/button'
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { Textarea } from '@/components/ui/textarea'
import { accounts } from '@/lib/accounts-store'
import { api, errorMessage } from '@/lib/api'
import type { AddResult } from '@/lib/types'

export function AddAccountsDialog({
  open,
  onOpenChange,
  groups,
}: {
  open: boolean
  onOpenChange: (open: boolean) => void
  groups: string[]
}) {
  const [text, setText] = useState('')
  const [group, setGroup] = useState('')
  const [busy, setBusy] = useState(false)
  const [result, setResult] = useState<AddResult | null>(null)

  const count = text.split('\n').filter((l) => l.trim() && !l.trim().startsWith('#')).length

  function close(next: boolean) {
    if (busy) return
    onOpenChange(next)
    if (!next) {
      setText('')
      setResult(null)
    }
  }

  async function submit() {
    setBusy(true)
    try {
      const r = await api.addAccounts([text], group.trim() || null)
      setResult(r)
      // Never keep pasted cookies around longer than needed.
      setText('')
      await accounts.refresh()
      if (r.failed.length === 0) toast.success(`Added ${r.added}, updated ${r.updated}`)
    } catch (e) {
      toast.error(errorMessage(e))
    } finally {
      setBusy(false)
    }
  }

  return (
    <Dialog open={open} onOpenChange={close}>
      <DialogContent className="sm:max-w-xl">
        <DialogHeader>
          <DialogTitle>Add accounts</DialogTitle>
          <DialogDescription>
            Paste one .ROBLOSECURITY cookie per line. They are encrypted with Windows DPAPI and only sent to roblox.com.
          </DialogDescription>
        </DialogHeader>

        {result ? (
          <div className="flex flex-col gap-2 text-sm">
            <p>[+] added {result.added}</p>
            <p>[~] updated {result.updated}</p>
            <p className={result.failed.length ? 'text-destructive' : undefined}>[x] failed {result.failed.length}</p>
            {result.failed.length > 0 && (
              <ul className="max-h-40 overflow-y-auto border-l pl-3 text-xs text-muted-foreground">
                {result.failed.map((f) => (
                  <li key={f.line}>
                    line {f.line}: {f.reason}
                  </li>
                ))}
              </ul>
            )}
          </div>
        ) : (
          <div className="flex flex-col gap-4">
            <Textarea
              autoFocus
              spellCheck={false}
              autoComplete="off"
              className="h-48 resize-none font-mono text-xs break-all"
              placeholder="_|WARNING:-DO-NOT-SHARE-THIS…|_…"
              value={text}
              onChange={(e) => setText(e.target.value)}
            />
            <div className="flex items-center gap-3">
              <Label htmlFor="add-group" className="shrink-0">
                Group
              </Label>
              <Input
                id="add-group"
                list="add-group-options"
                placeholder="optional"
                value={group}
                onChange={(e) => setGroup(e.target.value)}
              />
              <datalist id="add-group-options">
                {groups.map((g) => (
                  <option key={g} value={g} />
                ))}
              </datalist>
            </div>
          </div>
        )}

        <DialogFooter>
          {result ? (
            <Button onClick={() => close(false)}>Done</Button>
          ) : (
            <>
              <Button variant="outline" onClick={() => close(false)} disabled={busy}>
                Cancel
              </Button>
              <Button onClick={submit} disabled={busy || count === 0}>
                {busy ? 'Checking…' : `Add ${count || ''}`.trim()}
              </Button>
            </>
          )}
        </DialogFooter>
      </DialogContent>
    </Dialog>
  )
}
