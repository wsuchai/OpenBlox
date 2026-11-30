import { HeadContent, Outlet, Scripts, createRootRoute, useLocation } from '@tanstack/react-router'
import { MotionConfig, motion } from 'motion/react'
import { useEffect } from 'react'
import { toast } from 'sonner'

import { AppSidebar } from '@/components/app-sidebar'
import { LaunchBar } from '@/components/launch-bar'
import { Toaster } from '@/components/ui/sonner'
import { TooltipProvider } from '@/components/ui/tooltip'
import { accounts } from '@/lib/accounts-store'
import { on } from '@/lib/api'
import { checkForUpdate } from '@/lib/updater'
import appCss from '../styles.css?url'

export const Route = createRootRoute({
  head: () => ({
    meta: [
      { charSet: 'utf-8' },
      { name: 'viewport', content: 'width=device-width, initial-scale=1' },
      { title: 'OpenBlox' },
    ],
    links: [{ rel: 'stylesheet', href: appCss }],
  }),
  shellComponent: RootDocument,
  component: RootLayout,
})

function RootDocument({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en">
      <head>
        <HeadContent />
      </head>
      <body>
        {children}
        <Scripts />
      </body>
    </html>
  )
}

function RootLayout() {
  const { pathname } = useLocation()

  useEffect(() => {
    const off = on('app:error', (e) => toast.error(e.message))
    off.catch(() => {}) // no Tauri backend (plain browser preview)
    accounts.listen().catch(() => {})
    // Quiet check on startup; only speaks up when an update exists.
    if (import.meta.env.PROD) checkForUpdate({ quiet: true })
    return () => {
      off.then((f) => f()).catch(() => {})
    }
  }, [])

  return (
    <MotionConfig reducedMotion="user">
      <TooltipProvider delayDuration={300}>
        <div className="flex h-screen">
          <AppSidebar />
          <main className="relative flex min-w-0 flex-1 flex-col">
            {/* Entrance only: <Outlet /> always renders the current route, so an exit animation
                would fade out the new page's content. Remounting by path replays the entrance. */}
            <motion.div
              key={pathname}
              className="flex min-h-0 flex-1 flex-col"
              initial={{ opacity: 0, y: 6 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ duration: 0.18, ease: 'easeOut' }}
            >
              <Outlet />
            </motion.div>
            <LaunchBar />
          </main>
        </div>
        <Toaster position="top-right" />
      </TooltipProvider>
    </MotionConfig>
  )
}
