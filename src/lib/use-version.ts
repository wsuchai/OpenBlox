import { getVersion } from '@tauri-apps/api/app'
import { useEffect, useState } from 'react'

/** The running app's version, from tauri.conf.json. Null outside Tauri. */
export function useAppVersion(): string | null {
  const [version, setVersion] = useState<string | null>(null)
  useEffect(() => {
    getVersion().then(setVersion, () => {})
  }, [])
  return version
}
