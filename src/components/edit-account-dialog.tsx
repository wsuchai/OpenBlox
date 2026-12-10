import { useEffect, useState } from 'react'
import { toast } from 'sonner'

import { Button } from '@/components/ui/button'
import { Dialog, DialogContent, DialogFooter, DialogHeader, DialogTitle } from '@/components/ui/dialog'
import { GroupsInput } from '@/components/groups-input'
import { Input } from '@/components/ui/input'
import { Label } from '@/components/ui/label'
import { accounts } from '@/lib/accounts-store'
import { api, errorMessage } from '@/lib/api'
import type { AccountDto } from '@/lib/types'

export function EditAccountDialog({
  account,
  groups: allGroups,
  onClose,
}: {
  account: AccountDto | null
  groups: string[]
  onClose: () => void
}) {
  const [alias, setAlias] = useState('')
  const [groups, setGroups] = useState<string[]>([])

  useEffect(() => {
    setAlias(account?.alias ?? '')
    setGroups(account?.groups ?? [])
  }, [account])

  async function save() {
    if (!account) return
    try {
      await api.updateAccount(account.id, alias.trim() || null, groups)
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
            <Label htmlFor="edit-groups">Groups</Label>
            <GroupsInput id="edit-groups" value={groups} onChange={setGroups} suggestions={allGroups} />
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
