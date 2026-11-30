import { cn } from '@/lib/utils'

/** OpenBlox mark: an open box with its lid lifted. Same geometry as src-tauri/icons/openblox.svg, themed. */
export function LogoMark({ className }: { className?: string }) {
  return (
    <svg viewBox="270 130 484 796" aria-hidden className={cn('shrink-0', className)}>
      <g className="stroke-background" strokeWidth={18} strokeLinejoin="round">
        <polygon points="512,150 731,276 512,402 293,276" className="fill-foreground" />
        <polygon points="293,276 512,402 512,446 293,320" className="fill-foreground/80" />
        <polygon points="512,402 731,276 731,320 512,446" className="fill-foreground/60" />
        <polygon points="512,470 731,596 512,722 293,596" className="fill-muted" />
        <polygon points="293,596 512,722 512,904 293,778" className="fill-foreground" />
        <polygon points="512,722 731,596 731,778 512,904" className="fill-foreground/70" />
      </g>
    </svg>
  )
}

export function Logo() {
  return (
    <div className="flex items-center gap-2.5 select-none" aria-label="OpenBlox">
      <LogoMark className="h-10" />
      <div className="flex flex-col leading-none">
        <span className="text-base font-bold tracking-tight">openblox</span>
        <span className="mt-1 text-[10px] text-muted-foreground">[multi-launcher]</span>
      </div>
    </div>
  )
}
