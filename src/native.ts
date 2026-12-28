import type { Effort } from './domain'
import type { ImportSummary } from './domain'
import { invoke, Channel, isTauri } from '@tauri-apps/api/core'
import type { Action, JobCommand, Pending, Provider, Tool, Workspace, Worker } from './domain'
import { profile, localFiles } from './prefs'
import { backups } from './native/backup'
import type { ToolCommand, ToolResponse } from './tools'
import type { AgentPhase } from './activity'
export interface Update {
  version: string
  name: string
  sha256: string
  size: number
  signing: 'notarized' | 'unsigned' | 'authenticode'
}
export interface ModelHistory {
  enabled: boolean
  rows: {
    service: string
    model: string | null
    at: number
    elapsed: number
    issue:
      'auth' | 'limit' | 'timeout' | 'offline' | 'format' | 'service' | 'process' | 'other' | null
    usage: { input: number | null; output: number | null; usd: number | null }
  }[]
}
export interface QuotaWindow {
  remaining: number
  minutes: number | null
  reset: number | null
}
// The only desktop boundary. Rust checks service URLs and owns CLI arguments.
type Routing = { main: Provider | null; workers: Worker[] }
export type DesktopSignal =
  { kind: 'compose' } | { kind: 'reminder'; id: number; due: number } | { kind: 'failed' }
export const desktop = {
  openWeb: (url: string) => invoke<void>('open_web', { url }),
  backups,
  async bind(receive: (event: DesktopSignal) => void) {
    if (!isTauri()) return false
    await invoke<void>('desktop_bind', { events: new Channel<DesktopSignal>(receive) })
    return true
  },
  tray: (enabled: boolean, chinese: boolean) => invoke<void>('desktop_tray', { enabled, chinese }),
  shortcut: (enabled: boolean) => invoke<void>('desktop_shortcut', { enabled }),
  notifications: (enabled: boolean, request: boolean) =>
    invoke<void>('desktop_notifications', { enabled, request }),
  schedule: (dates: { id: number; due: number }[], chinese: boolean) =>
    invoke<void>('desktop_schedule', { dates, chinese }),
  chooseProject: () => invoke<string | null>('choose_project'),
  chooseToolFolder: () => invoke<string | null>('choose_tool_folder'),
  tool: <C extends ToolCommand>(command: C) => invoke<ToolResponse<C>>('tool_command', { command }),
  attachment: (id: number) => invoke<string>('attachment', { id }),
  exportCalendar: (calendar: string) => invoke<string>('export_calendar', { calendar }),
  checkUpdate: () => invoke<Update | null>('check_update'),
  downloadUpdate: ({ version, sha256 }: Update) =>
    invoke<string>('download_update', { version, sha256 }),
  modelHistory: (enabled: boolean | null, clear: boolean) =>
    invoke<ModelHistory>('model_history', { enabled, clear }),
  sync(config: Routing, refresh: () => void) {
    if (!isTauri()) return Promise.resolve()
    const events = new Channel<null>()
    events.onmessage = refresh
    return invoke<void>('sync_scheduler', { config, events })
  },
  job: (command: JobCommand, config: Routing) => invoke<void>('job_command', { command, config }),
  reviewDue: () => invoke<number>('review_due'),
  pending: () => invoke<Pending[]>('pending'),
  read: () => invoke<Workspace>('workspace'),
  apply: (action: Action, schedule = false) =>
    invoke<number | ImportSummary>('apply', { action, schedule }),
  discover: () => invoke<Tool[]>('discover'),
  saveKey: (base: string, key: string) => invoke<void>('save_key', { base, key }),
  deleteKey: (base: string) => invoke<void>('delete_key', { base }),
  probe: (provider: Provider, modelsOnly = false) =>
    invoke<{
      version: string
      status: string
      models: string[]
      efforts?: Record<string, Effort[]>
      limits?: QuotaWindow[]
    }>('probe', {
      provider,
      modelsOnly,
    }),
  runComment: (
    task: number,
    comment: number,
    provider: Provider,
    workers: Worker[],
    report: (phase: AgentPhase) => void,
  ) =>
    invoke<void>('respond_comment', {
      task,
      comment,
      provider,
      workers,
      nickname: profile.value === '我' ? undefined : profile.value,
      progress: new Channel<AgentPhase>(report),
    }),
  respond: (
    id: number,
    provider: Provider,
    workers: Worker[],
    report: (phase: AgentPhase) => void,
  ) =>
    invoke<void>('respond', {
      localFiles: localFiles.value,
      id,
      provider,
      workers,
      nickname: profile.value === '我' ? undefined : profile.value,
      progress: new Channel<AgentPhase>(report),
    }),
}
