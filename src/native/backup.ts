// All backup commands accept opaque tokens or data, never native paths.
import { invoke } from '@tauri-apps/api/core'
import type { Preferences, Preview, RestoreAPI } from '../backup'

const restoreAPI: RestoreAPI = {
  prepare: (token, preferences) =>
    invoke('prepare_restore', { token, preferences, confirmed: true }),
  commit: (token, preferences) => invoke('commit_restore', { token, preferences }),
  pending: () => invoke('pending_restore'),
  cancel: (token, preferences) => invoke('cancel_restore', { token, preferences }),
}
export const backups = {
  ...restoreAPI,
  export: (preferences: Preferences) => invoke<string>('export_backup', { preferences }),
  inspect: (bytes: ArrayBuffer) => invoke<Preview>('inspect_backup', bytes),
  reveal: () => invoke<void>('show_backups'),
}
