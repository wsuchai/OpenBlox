import {
  type ColumnDef,
  type RowSelectionState,
  type SortingState,
  flexRender,
  getCoreRowModel,
  getFilteredRowModel,
  getSortedRowModel,
  useReactTable,
} from '@tanstack/react-table'
import { useVirtualizer } from '@tanstack/react-virtual'
import { MoreHorizontal } from 'lucide-react'
import { AnimatePresence, motion } from 'motion/react'
import { useMemo, useRef, useState } from 'react'

import { RunBadge, StatusBadge } from '@/components/status-badge'
import { Badge } from '@/components/ui/badge'
import { Button } from '@/components/ui/button'
import { Checkbox } from '@/components/ui/checkbox'
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuSeparator,
  ContextMenuTrigger,
} from '@/components/ui/context-menu'
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from '@/components/ui/dropdown-menu'
import type { AccountDto } from '@/lib/types'
import { cn } from '@/lib/utils'

/** Above this many rows: virtualize and drop row layout animation (spec). */
const VIRTUAL_THRESHOLD = 100
const ROW_HEIGHT = 41

export type RowActions = {
  onEdit: (a: AccountDto) => void
  onCheck: (ids: number[]) => void
  onRemove: (ids: number[]) => void
}

function ago(unix: number | null): string {
  if (!unix) return '—'
  const s = Math.max(0, Math.floor(Date.now() / 1000) - unix)
  if (s < 60) return 'just now'
  if (s < 3600) return `${Math.floor(s / 60)}m ago`
  if (s < 86400) return `${Math.floor(s / 3600)}h ago`
  return `${Math.floor(s / 86400)}d ago`
}

export function AccountTable({
  data,
  search,
  group,
  selected,
  checking,
  onSelectedChange,
  actions,
}: {
  data: AccountDto[]
  search: string
  group: string | null
  selected: ReadonlySet<number>
  checking: ReadonlySet<number>
  onSelectedChange: (ids: number[]) => void
  actions: RowActions
}) {
  const [sorting, setSorting] = useState<SortingState>([])

  const rows = useMemo(
    () =>
      group === null
        ? data
        : data.filter((a) => (group === '' ? a.groups.length === 0 : a.groups.includes(group))),
    [data, group],
  )

  const columns = useMemo<ColumnDef<AccountDto>[]>(
    () => [
      {
        id: 'select',
        size: 36,
        header: ({ table }) => (
          <Checkbox
            aria-label="Select all"
            checked={table.getIsAllRowsSelected() || (table.getIsSomeRowsSelected() && 'indeterminate')}
            onCheckedChange={(v) => table.toggleAllRowsSelected(!!v)}
          />
        ),
        cell: ({ row }) => (
          <Checkbox
            aria-label="Select row"
            checked={row.getIsSelected()}
            onCheckedChange={(v) => row.toggleSelected(!!v)}
            onClick={(e) => e.stopPropagation()}
          />
        ),
      },
      {
        id: 'name',
        header: 'Account',
        accessorFn: (a) => `${a.alias ?? ''} ${a.displayName} ${a.username} ${a.userId}`,
        sortingFn: (a, b) =>
          (a.original.alias ?? a.original.username).localeCompare(b.original.alias ?? b.original.username),
        cell: ({ row: { original: a } }) => (
          <div className="flex min-w-0 flex-col">
            <span className="truncate font-medium">{a.alias ?? a.displayName}</span>
            <span className="truncate text-xs text-muted-foreground">@{a.username}</span>
          </div>
        ),
      },
      {
        id: 'userId',
        header: 'User ID',
        accessorKey: 'userId',
        cell: ({ getValue }) => <span className="text-muted-foreground tabular-nums">{getValue<number>()}</span>,
      },
      {
        id: 'group',
        header: 'Groups',
        accessorFn: (a) => a.groups.join(', '),
        cell: ({ row: { original: a } }) =>
          a.groups.length ? (
            <div className="flex flex-wrap gap-1">
              {a.groups.map((g) => (
                <Badge key={g} variant="secondary">
                  {g}
                </Badge>
              ))}
            </div>
          ) : (
            <span className="text-muted-foreground">—</span>
          ),
      },
      {
        id: 'status',
        header: 'Status',
        accessorKey: 'status',
        cell: ({ row: { original: a } }) => <StatusBadge status={a.status} checking={checking.has(a.id)} />,
      },
      {
        id: 'run',
        header: 'Run',
        accessorKey: 'runState',
        cell: ({ row: { original: a } }) => <RunBadge runState={a.runState} />,
      },
      {
        id: 'checked',
        header: 'Checked',
        accessorFn: (a) => a.lastChecked ?? 0,
        cell: ({ row: { original: a } }) => <span className="text-muted-foreground">{ago(a.lastChecked)}</span>,
      },
      {
        id: 'actions',
        size: 40,
        cell: ({ row: { original: a } }) => (
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <Button variant="ghost" size="icon" className="size-7" aria-label="Row actions">
                <MoreHorizontal />
              </Button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end">
              <DropdownMenuItem onSelect={() => actions.onEdit(a)}>Edit</DropdownMenuItem>
              <DropdownMenuItem onSelect={() => actions.onCheck([a.id])}>Check status</DropdownMenuItem>
              <DropdownMenuSeparator />
              <DropdownMenuItem variant="destructive" onSelect={() => actions.onRemove([a.id])}>
                Remove
              </DropdownMenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
        ),
      },
    ],
    [actions, checking],
  )

  const rowSelection = useMemo<RowSelectionState>(
    () => Object.fromEntries([...selected].map((id) => [String(id), true])),
    [selected],
  )

  const table = useReactTable({
    data: rows,
    columns,
    getRowId: (a) => String(a.id),
    state: { rowSelection, sorting, globalFilter: search },
    onSortingChange: setSorting,
    onRowSelectionChange: (updater) => {
      const next = typeof updater === 'function' ? updater(rowSelection) : updater
      onSelectedChange(
        Object.entries(next)
          .filter(([, v]) => v)
          .map(([k]) => Number(k)),
      )
    },
    globalFilterFn: 'includesString',
    getCoreRowModel: getCoreRowModel(),
    getFilteredRowModel: getFilteredRowModel(),
    getSortedRowModel: getSortedRowModel(),
  })

  const visible = table.getRowModel().rows
  const virtual = visible.length > VIRTUAL_THRESHOLD
  const scrollRef = useRef<HTMLDivElement>(null)
  const virtualizer = useVirtualizer({
    count: visible.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => ROW_HEIGHT,
    overscan: 12,
    enabled: virtual,
  })

  /** Right-click acts on the selection if the row is in it, otherwise on that row alone. */
  const targetIds = (a: AccountDto) => (selected.has(a.id) ? [...selected] : [a.id])

  function renderRow(index: number, style?: React.CSSProperties) {
    const row = visible[index]
    const a = row.original
    const cells = row.getVisibleCells().map((cell) => (
      <td key={cell.id} className="px-3 py-2 align-middle" style={{ width: cell.column.columnDef.size }}>
        {flexRender(cell.column.columnDef.cell, cell.getContext())}
      </td>
    ))
    const className = cn(
      'border-b transition-colors hover:bg-muted/60 data-[state=selected]:bg-muted',
      a.status === 'expired' || a.status === 'banned' ? 'text-muted-foreground' : undefined,
    )
    const selectedState = row.getIsSelected() ? 'selected' : undefined
    const onClick = (e: React.MouseEvent) => {
      if (e.ctrlKey || e.metaKey) row.toggleSelected()
      else onSelectedChange([a.id])
    }

    const tr = virtual ? (
      <tr key={row.id} data-state={selectedState} className={className} style={style} onClick={onClick}>
        {cells}
      </tr>
    ) : (
      <motion.tr
        key={row.id}
        layout="position"
        initial={{ opacity: 0 }}
        animate={{ opacity: 1 }}
        exit={{ opacity: 0 }}
        transition={{ duration: 0.18 }}
        data-state={selectedState}
        className={className}
        onClick={onClick}
      >
        {cells}
      </motion.tr>
    )

    return (
      <ContextMenu key={row.id}>
        <ContextMenuTrigger asChild>{tr}</ContextMenuTrigger>
        <ContextMenuContent>
          <ContextMenuItem onSelect={() => actions.onEdit(a)}>Edit</ContextMenuItem>
          <ContextMenuItem onSelect={() => actions.onCheck(targetIds(a))}>
            Check status{targetIds(a).length > 1 ? ` (${targetIds(a).length})` : ''}
          </ContextMenuItem>
          <ContextMenuSeparator />
          <ContextMenuItem variant="destructive" onSelect={() => actions.onRemove(targetIds(a))}>
            Remove{targetIds(a).length > 1 ? ` (${targetIds(a).length})` : ''}
          </ContextMenuItem>
        </ContextMenuContent>
      </ContextMenu>
    )
  }

  const items = virtualizer.getVirtualItems()
  const padTop = virtual && items.length ? items[0].start : 0
  const padBottom = virtual && items.length ? virtualizer.getTotalSize() - items[items.length - 1].end : 0

  return (
    <div ref={scrollRef} className="min-h-0 flex-1 overflow-auto">
      <table className="w-full caption-bottom text-sm">
        <thead className="sticky top-0 z-10 bg-background">
          {table.getHeaderGroups().map((hg) => (
            <tr key={hg.id} className="border-b">
              {hg.headers.map((h) => (
                <th
                  key={h.id}
                  className="h-9 px-3 text-left align-middle text-xs font-medium whitespace-nowrap text-muted-foreground select-none"
                  style={{ width: h.column.columnDef.size }}
                  onClick={h.column.getCanSort() && h.id !== 'select' ? h.column.getToggleSortingHandler() : undefined}
                >
                  {flexRender(h.column.columnDef.header, h.getContext())}
                  {{ asc: ' ↑', desc: ' ↓' }[h.column.getIsSorted() as string] ?? null}
                </th>
              ))}
            </tr>
          ))}
        </thead>
        <tbody>
          {virtual ? (
            <>
              {padTop > 0 && <tr style={{ height: padTop }} />}
              {items.map((vi) => renderRow(vi.index, { height: ROW_HEIGHT }))}
              {padBottom > 0 && <tr style={{ height: padBottom }} />}
            </>
          ) : (
            <AnimatePresence initial={false}>{visible.map((_, i) => renderRow(i))}</AnimatePresence>
          )}
        </tbody>
      </table>
      {visible.length === 0 && (
        <p className="p-10 text-center text-muted-foreground">
          {data.length === 0 ? '[+] No accounts yet. Add some with your cookies.' : '[-] No accounts match.'}
        </p>
      )}
    </div>
  )
}
