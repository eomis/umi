import { invoke, Channel, isTauri } from '@tauri-apps/api/core'
import type { Action, JobCommand, Pending, Provider, Tool, Workspace, Worker } from './domain'
import { profile } from './prefs'
import type { AgentPhase } from './activity'
export interface QuotaWindow {
  remaining: number
  minutes: number | null
  reset: number | null
}
// The only desktop boundary. Rust checks service URLs and owns CLI arguments.
type Routing = { main: Provider | null; workers: Worker[] }
export const desktop = {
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
  apply: (action: Action, schedule = false) => invoke<number>('apply', { action, schedule }),
  discover: () => invoke<Tool[]>('discover'),
  saveKey: (base: string, key: string) => invoke<void>('save_key', { base, key }),
  deleteKey: (base: string) => invoke<void>('delete_key', { base }),
  probe: (provider: Provider, modelsOnly = false) =>
    invoke<{ version: string; status: string; models: string[]; limits?: QuotaWindow[] }>('probe', {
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
      id,
      provider,
      workers,
      nickname: profile.value === '我' ? undefined : profile.value,
      progress: new Channel<AgentPhase>(report),
    }),
}
