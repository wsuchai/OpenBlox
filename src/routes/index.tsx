import { createFileRoute } from '@tanstack/react-router'
import { Plus, RefreshCw, Search, Trash2 } from 'lucide-react'
import { useEffect, useMemo, useState } from 'react'
import { toast } from 'sonner'

import { AccountTable, type RowActions } from '@/components/account-table'
import { AddAccountsDialog } from '@/components/add-accounts-dialog'
import { EditAccountDialog } from '@/components/edit-account-dialog'
import { PageHeader } from '@/components/page-header'
import { Button } from '@/components/ui/button'
import { Input } from '@/components/ui/input'
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select'
import { accounts, useAccounts } from '@/lib/accounts-store'
import { errorMessage } from '@/lib/api'
import type { AccountDto } from '@/lib/types'

export const Route = createFileRoute('/')({ component: AccountsPage })

const ALL = '__all__'
const NONE = '__none__'

function AccountsPage() {
  const { accounts: list, loaded, error, selected, checking } = useAccounts()
  const [search, setSearch] = useState('')
  const [groupFilter, setGroupFilter] = useState(ALL)
  const [adding, setAdding] = useState(false)
  const [editing, setEditing] = useState<AccountDto | null>(null)

  useEffect(() => {
    accounts.refresh()
  }, [])

  const groups = useMemo(
    () => [...new Set(list.flatMap((a) => a.groups))].sort((a, b) => a.localeCompare(b)),
    [list],
  )

  const actions = useMemo<RowActions>(
    () => ({
      onEdit: setEditing,
      onCheck: (ids) => accounts.check(ids).catch((e) => toast.error(errorMessage(e))),
      onRemove: async (ids) => {
        const names = list.filter((a) => ids.includes(a.id)).map((a) => a.username)
        const label = names.length === 1 ? names[0] : `${names.length} accounts`
        if (!window.confirm(`Remove ${label}? The stored cookie is deleted.`)) return
        try {
          await accounts.remove(ids)
          toast.success(`Removed ${label}`)
        } catch (e) {
          toast.error(errorMessage(e))
        }
      },
    }),
    [list],
  )

  const selectedIds = [...selected]
  const group = groupFilter === ALL ? null : groupFilter === NONE ? '' : groupFilter

  return (
    <>
      <PageHeader title="Accounts">
        <span className="mr-2 text-xs text-muted-foreground">
          {selected.size > 0 ? `${selected.size} / ${list.length} selected` : `${list.length} accounts`}
        </span>
        <Button
          variant="outline"
          size="sm"
          disabled={list.length === 0 || checking.size > 0}
          onClick={() => actions.onCheck(selectedIds.length ? selectedIds : list.map((a) => a.id))}
        >
          <RefreshCw className={checking.size > 0 ? 'animate-spin' : undefined} />
          {selectedIds.length ? 'Check selected' : 'Check all'}
        </Button>
        <Button
          variant="outline"
          size="sm"
          disabled={selectedIds.length === 0}
          onClick={() => actions.onRemove(selectedIds)}
        >
          <Trash2 />
          Remove
        </Button>
        <Button size="sm" onClick={() => setAdding(true)}>
          <Plus />
          Add
        </Button>
      </PageHeader>

      <div className="flex shrink-0 items-center gap-2 border-b px-6 py-2">
        <div className="relative max-w-xs flex-1">
          <Search className="pointer-events-none absolute top-1/2 left-2.5 size-4 -translate-y-1/2 text-muted-foreground" />
          <Input
            className="h-8 pl-8"
            placeholder="Search name, alias, ID"
            value={search}
            onChange={(e) => setSearch(e.target.value)}
          />
        </div>
        <Select value={groupFilter} onValueChange={setGroupFilter}>
          <SelectTrigger size="sm" className="w-40">
            <SelectValue />
          </SelectTrigger>
          <SelectContent>
            <SelectItem value={ALL}>All groups</SelectItem>
            <SelectItem value={NONE}>No group</SelectItem>
            {groups.map((g) => (
              <SelectItem key={g} value={g}>
                {g}
              </SelectItem>
            ))}
          </SelectContent>
        </Select>
      </div>

      {error ? (
        <p className="p-10 text-center text-destructive">[x] {error}</p>
      ) : !loaded ? (
        <p className="p-10 text-center text-muted-foreground">loading…</p>
      ) : (
        <AccountTable
          data={list}
          search={search}
          group={group}
          selected={selected}
          checking={checking}
          onSelectedChange={(ids) => accounts.setSelected(ids)}
          actions={actions}
        />
      )}

      <AddAccountsDialog open={adding} onOpenChange={setAdding} groups={groups} />
      <EditAccountDialog account={editing} groups={groups} onClose={() => setEditing(null)} />
    </>
  )
}
