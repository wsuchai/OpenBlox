import { Link } from '@tanstack/react-router'
import { Settings2, Users } from 'lucide-react'

import { Logo } from '@/components/logo'
import { useAppVersion } from '@/lib/use-version'

const NAV = [
  { to: '/', label: 'Accounts', icon: Users },
  { to: '/settings', label: 'Settings', icon: Settings2 },
] as const

export function AppSidebar() {
  const version = useAppVersion()
  return (
    <aside className="flex w-52 shrink-0 flex-col border-r bg-background">
      <div className="px-4 pt-5 pb-5">
        <Logo />
      </div>
      <nav className="flex flex-col gap-px px-2">
        {NAV.map(({ to, label, icon: Icon }) => (
          <Link
            key={to}
            to={to}
            activeOptions={{ exact: true }}
            className="flex items-center gap-2 rounded-md px-2 py-1.5 text-muted-foreground transition-colors hover:bg-accent hover:text-foreground data-[status=active]:bg-accent data-[status=active]:font-medium data-[status=active]:text-foreground"
          >
            <Icon className="size-4" />
            {label}
          </Link>
        ))}
      </nav>
      <div className="mt-auto border-t px-4 py-3 text-xs text-muted-foreground">
        {version ? `v${version}` : 'dev'} · local only
      </div>
    </aside>
  )
}
