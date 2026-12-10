import { X } from 'lucide-react'
import { useId, useState } from 'react'

import { Badge } from '@/components/ui/badge'
import { cn } from '@/lib/utils'

/** Adds `name` unless it is blank or already there (ignoring case). */
function withGroup(groups: string[], name: string): string[] {
  const g = name.trim()
  if (!g || groups.some((o) => o.toLowerCase() === g.toLowerCase())) return groups
  return [...groups, g]
}

/** Groups as removable chips. Enter, comma or leaving the field adds what was typed. */
export function GroupsInput({
  id,
  value,
  onChange,
  suggestions,
  className,
}: {
  id?: string
  value: string[]
  onChange: (groups: string[]) => void
  suggestions: string[]
  className?: string
}) {
  const [text, setText] = useState('')
  const listId = useId()

  function commit(...names: string[]) {
    const next = (names.length ? names : [text]).reduce(withGroup, value)
    if (next !== value) onChange(next)
    setText('')
  }

  return (
    <div
      className={cn(
        'flex min-h-9 w-full flex-wrap items-center gap-1 rounded-md border border-input bg-transparent px-2 py-1 shadow-xs dark:bg-input/30',
        'focus-within:border-ring focus-within:ring-[3px] focus-within:ring-ring/50',
        className,
      )}
    >
      {value.map((g) => (
        <Badge key={g} variant="secondary" className="gap-1 pr-1">
          {g}
          <button
            type="button"
            aria-label={`Remove ${g}`}
            className="rounded-full p-0.5 hover:bg-foreground/10"
            onClick={() => onChange(value.filter((o) => o !== g))}
          >
            <X />
          </button>
        </Badge>
      ))}
      <input
        id={id}
        list={listId}
        className="h-7 min-w-24 flex-1 bg-transparent text-base outline-none placeholder:text-muted-foreground md:text-sm"
        placeholder={value.length ? '' : 'optional'}
        value={text}
        onChange={(e) => {
          const v = e.target.value
          // Picking from the datalist is not typing: it has no insertText input type.
          const native = e.nativeEvent
          const picked = !(native instanceof InputEvent) || native.inputType === 'insertReplacementText'
          if (picked && suggestions.includes(v)) {
            commit(v)
          } else if (v.includes(',')) {
            // Everything before the last comma becomes groups; the rest stays in the field.
            const parts = v.split(',')
            const rest = parts.pop() ?? ''
            commit(...parts)
            setText(rest)
          } else {
            setText(v)
          }
        }}
        onKeyDown={(e) => {
          if (e.key === 'Enter' && text.trim()) {
            e.preventDefault()
            commit()
          } else if (e.key === 'Backspace' && !text && value.length) {
            onChange(value.slice(0, -1))
          }
        }}
        onBlur={() => commit()}
      />
      <datalist id={listId}>
        {suggestions
          .filter((g) => !value.includes(g))
          .map((g) => (
            <option key={g} value={g} />
          ))}
      </datalist>
    </div>
  )
}
