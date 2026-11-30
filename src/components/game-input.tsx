import { ChevronDown, Gamepad2 } from 'lucide-react'
import { useRef, useState } from 'react'

import { Input } from '@/components/ui/input'
import type { GamePreset } from '@/lib/types'
import { cn } from '@/lib/utils'

export function findGame(text: string, games: GamePreset[]): GamePreset | undefined {
  const t = text.trim().toLowerCase()
  return games.find((g) => g.name.trim().toLowerCase() === t)
}

/**
 * Combo box: type a Place ID or game link, or pick a saved game. Typing the start of a saved
 * game's name shows the rest inline; Tab or → accepts it.
 */
export function GameInput({
  value,
  onChange,
  games,
  className,
}: {
  value: string
  onChange: (value: string) => void
  games: GamePreset[]
  className?: string
}) {
  const [open, setOpen] = useState(false)
  const [active, setActive] = useState(0)
  // Opened from the chevron: list every game, not just those matching the text.
  const [browse, setBrowse] = useState(false)
  const input = useRef<HTMLInputElement>(null)

  const picked = findGame(value, games)
  const q = value.trim().toLowerCase()
  const matches =
    browse || picked || !q ? games : games.filter((g) => g.name.toLowerCase().includes(q) || String(g.place_id).includes(q))
  const show = open && matches.length > 0
  // Inline completion: only when the text is the start of a name, so the case typed still lines up.
  const completion =
    !picked && value && !/^\s/.test(value)
      ? games.find((g) => g.name.toLowerCase().startsWith(value.toLowerCase()))
      : undefined
  const ghost = completion ? completion.name.slice(value.length) : ''

  function pick(g: GamePreset) {
    onChange(g.name)
    setOpen(false)
  }

  return (
    <div className={cn('relative', className)}>
      <Input
        ref={input}
        aria-label="Game, Place ID or game link"
        role="combobox"
        aria-expanded={show}
        aria-autocomplete="both"
        className={cn('h-8', games.length > 0 && (picked ? 'pr-28' : 'pr-8'))}
        placeholder={games.length ? 'Game name, Place ID or link' : 'Place ID or game link'}
        value={value}
        spellCheck={false}
        onFocus={() => setOpen(true)}
        onBlur={() => setOpen(false)}
        onChange={(e) => {
          onChange(e.target.value)
          setActive(0)
          setBrowse(false)
          setOpen(true)
        }}
        onKeyDown={(e) => {
          const atEnd = e.currentTarget.selectionStart === value.length
          if (completion && (e.key === 'Tab' || (e.key === 'ArrowRight' && atEnd))) {
            e.preventDefault()
            pick(completion)
            return
          }
          if (!show) {
            if (e.key === 'ArrowDown' && games.length) setOpen(true)
            return
          }
          if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
            e.preventDefault()
            const step = e.key === 'ArrowDown' ? 1 : -1
            setActive((i) => (i + step + matches.length) % matches.length)
          } else if (e.key === 'Enter') {
            e.preventDefault()
            pick(matches[Math.min(active, matches.length - 1)])
          } else if (e.key === 'Escape') {
            setOpen(false)
          }
        }}
      />
      {ghost && (
        <div
          aria-hidden
          className="pointer-events-none absolute inset-0 flex items-center overflow-hidden border border-transparent px-3 text-base whitespace-pre md:text-sm"
        >
          <span className="invisible">{value}</span>
          <span className="text-muted-foreground">{ghost}</span>
        </div>
      )}
      {games.length > 0 && (
        <div className="absolute inset-y-0 right-1 flex items-center gap-1">
          {picked && <span className="text-xs text-muted-foreground tabular-nums">{picked.place_id}</span>}
          <button
            type="button"
            tabIndex={-1}
            aria-label="Show saved games"
            className="flex size-6 items-center justify-center rounded-sm text-muted-foreground hover:bg-accent hover:text-accent-foreground"
            // mousedown, not click: keeps focus in the input so the list doesn't close on blur.
            onMouseDown={(e) => {
              e.preventDefault()
              setActive(0)
              if (show) {
                setOpen(false)
                return
              }
              setBrowse(true)
              setOpen(true)
              input.current?.focus()
            }}
          >
            <ChevronDown className={cn('size-4 transition-transform', show && 'rotate-180')} />
          </button>
        </div>
      )}
      {show && (
        <ul
          role="listbox"
          className="absolute bottom-full left-0 z-50 mb-1 max-h-60 w-full min-w-56 overflow-y-auto rounded-md border bg-popover p-1 text-popover-foreground shadow-md"
        >
          {matches.map((g, i) => (
            <li
              key={g.name}
              role="option"
              aria-selected={i === active}
              onMouseDown={(e) => {
                e.preventDefault()
                pick(g)
              }}
              onMouseEnter={() => setActive(i)}
              className={cn(
                'flex cursor-default items-center gap-2 rounded-sm px-2 py-1.5 text-sm',
                i === active && 'bg-accent text-accent-foreground',
              )}
            >
              <Gamepad2 className="size-4 shrink-0 text-muted-foreground" />
              <span className="flex-1 truncate">{g.name}</span>
              <span className="text-xs text-muted-foreground tabular-nums">{g.place_id}</span>
            </li>
          ))}
        </ul>
      )}
    </div>
  )
}
