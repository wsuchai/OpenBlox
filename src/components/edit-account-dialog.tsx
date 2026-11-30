import { useEffect, useState } from 'react'
import { toast } from 'sonner'

import { Button } from '@/components/ui/button'
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { accounts } from '@/lib/accounts-store'
import { api, errorMessage } from '@/lib/api'
import type { AccountDto } from '@/lib/types'

export function EditAccountDialog({ account, onClose }: { account: AccountDto | null; onClose: () => void }) {
  const [alias, setAlias] = useState('')
  const [group, setGroup] = useState('')

  useEffect(() => {
    setAlias(account?.alias ?? '')
    setGroup(account?.group ?? '')
  }, [account])

  async function save() {
    if (!account) return
    try {
      await api.updateAccount(account.id, alias.trim() || null, group.trim() || null)
      await accounts.refresh()
      onClose()
    } catch (e) {
      toast.error(errorMessage(e))
    }
  }

  return (
    <Dialog open={account !== null} onOpenChange={(o) => !o && onClose()}>
      <DialogContent className="sm:max-w-md">
        <DialogHeader>
          <DialogTitle>Edit {account?.username}</DialogTitle>
        </DialogHeader>
        <form
          className="flex flex-col gap-4"
          onSubmit={(e) => {
            e.preventDefault()
            save()
          }}
        >
          <div className="flex flex-col gap-2">
            <Label htmlFor="edit-alias">Alias</Label>
            <Input id="edit-alias" value={alias} onChange={(e) => setAlias(e.target.value)} placeholder="optional" />
          </div>
          <div className="flex flex-col gap-2">
            <Label htmlFor="edit-group">Group</Label>
            <Input id="edit-group" value={group} onChange={(e) => setGroup(e.target.value)} placeholder="optional" />
          </div>
          <DialogFooter>
            <Button type="button" variant="outline" onClick={onClose}>
              Cancel
            </Button>
            <Button type="submit">Save</Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  )
}
