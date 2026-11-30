import { relaunch } from '@tauri-apps/plugin-process'
import { check, type Update } from '@tauri-apps/plugin-updater'
import { toast } from 'sonner'

import { errorMessage } from './api'

/** Downloads, installs and restarts. Progress shows in one toast. */
export async function installUpdate(update: Update) {
  const id = toast.loading(`Downloading ${update.version}…`)
  try {
    let total = 0
    let got = 0
    await update.downloadAndInstall((e) => {
      if (e.event === 'Started') total = e.data.contentLength ?? 0
      if (e.event === 'Progress') {
        got += e.data.chunkLength
        if (total) toast.loading(`Downloading ${update.version}… ${Math.round((got / total) * 100)}%`, { id })
      }
      if (e.event === 'Finished') toast.loading('Installing…', { id })
    })
    await relaunch()
  } catch (e) {
    toast.error(`Update failed: ${errorMessage(e)}`, { id })
  }
}

/**
 * Looks for a newer release. `quiet` (on startup) says nothing when up to date or offline;
 * a manual check reports every outcome.
 */
export async function checkForUpdate({ quiet }: { quiet: boolean }): Promise<Update | null> {
  try {
    const update = await check()
    if (!update) {
      if (!quiet) toast.success('OpenBlox is up to date')
      return null
    }
    toast(`OpenBlox ${update.version} is available`, {
      description: update.body?.split('\n')[0] || undefined,
      duration: Infinity,
      action: { label: 'Update now', onClick: () => installUpdate(update) },
    })
    return update
  } catch (e) {
    if (!quiet) toast.error(`Could not check for updates: ${errorMessage(e)}`)
    return null
  }
}
