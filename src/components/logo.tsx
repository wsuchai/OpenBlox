import logoUrl from '@/assets/logo.png'
import { cn } from '@/lib/utils'

/** OpenBlox mark. Same image as the app icons in src-tauri/icons (generated with `pnpm tauri icon src/assets/logo.png`). */
export function LogoMark({ className }: { className?: string }) {
  return <img src={logoUrl} alt="" aria-hidden draggable={false} className={cn('shrink-0', className)} />
}

export function Logo() {
  return (
    <div className="flex items-center gap-2.5 select-none" aria-label="OpenBlox">
      <LogoMark className="size-10" />
      <div className="flex flex-col leading-none">
        <span className="text-base font-bold tracking-tight">openblox</span>
        <span className="mt-1 text-[10px] text-muted-foreground">[multi-launcher]</span>
      </div>
    </div>
  )
}
