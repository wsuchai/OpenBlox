import { AnimatePresence, motion } from 'motion/react'

import { cn } from '@/lib/utils'
import type { RunState, Status } from '@/lib/types'

const STATUS: Record<Status, { label: string; tone: string }> = {
  unknown: { label: 'unknown', tone: 'text-status-idle' },
  valid: { label: 'valid', tone: 'text-status-ok' },
  expired: { label: 'expired', tone: 'text-status-warn' },
  banned: { label: 'banned', tone: 'text-status-bad' },
  error: { label: 'error', tone: 'text-status-bad' },
}

const RUN: Record<RunState, { label: string; tone: string }> = {
  idle: { label: 'idle', tone: 'text-status-idle' },
  queued: { label: 'queued', tone: 'text-status-info' },
  launching: { label: 'launching', tone: 'text-status-info' },
  running: { label: 'running', tone: 'text-status-ok' },
  crashed: { label: 'crashed', tone: 'text-status-bad' },
}

function Pill({ label, tone, pulse }: { label: string; tone: string; pulse?: boolean }) {
  return (
    <span className="relative inline-grid h-5 items-center">
      <AnimatePresence initial={false}>
        <motion.span
          key={label}
          className={cn('col-start-1 row-start-1 inline-flex items-center gap-1.5 text-xs whitespace-nowrap', tone)}
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          exit={{ opacity: 0 }}
          transition={{ duration: 0.2 }}
        >
          <span className={cn('size-1.5 rounded-full bg-current', pulse && 'animate-pulse')} />
          {label}
        </motion.span>
      </AnimatePresence>
    </span>
  )
}

export function StatusBadge({ status, checking }: { status: Status; checking?: boolean }) {
  if (checking) return <Pill label="checking" tone="text-status-info" pulse />
  return <Pill {...STATUS[status]} />
}

export function RunBadge({ runState }: { runState: RunState }) {
  return <Pill {...RUN[runState]} pulse={runState === 'launching' || runState === 'queued'} />
}
