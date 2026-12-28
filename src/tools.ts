import { locale, tr } from './i18n'
import type { Provider, Worker } from './domain'
import { matches } from './providers'

export interface Grants {
  root: string
  read: boolean
  create: boolean
  count: boolean
  skill: boolean
  endpoint: string
  allow: string[]
}
export interface Policy {
  revision: number
  grants: Grants
}
export const noGrants = (): Grants => ({
  root: '',
  read: false,
  create: false,
  count: false,
  skill: false,
  endpoint: '',
  allow: [],
})
export function grantsForSave(grants: Grants, names: string): Grants {
  return {
    ...grants,
    root: grants.read || grants.create || grants.count || grants.skill ? grants.root.trim() : '',
    endpoint: grants.endpoint.trim(),
    allow: grants.endpoint.trim() ? [...new Set(names.split(/[,\s]+/).filter(Boolean))] : [],
  }
}
export function skillAgents(sources: Provider[], workers: Worker[]) {
  const local = sources.filter((s) => s.type === 'ollama')
  return [
    ...local.map((s) => ({ agent: 'umi', model: s.model, role: '' })),
    ...workers.flatMap((w) =>
      w.enabled && w.provider.type === 'ollama' && local.some((s) => matches(s, w.provider))
        ? [{ agent: w.name, model: w.provider.model, role: w.prompt }]
        : [],
    ),
  ]
}
export interface FileProposal {
  path: string
  body: string
  source: number
}
export interface CreatedFile {
  kind: 'create'
  name: string
  path: string
  run: number
  comment: number | null
}
export function createAction({
  path,
  body,
  source,
}: Omit<FileProposal, 'source'> & { source?: number }): ToolAction {
  return { kind: 'create', path, body, source, language: locale.value === 'zh-CN' ? 'zh-CN' : 'en' }
}
export function grantCreate(current: Grants, root: string): Grants {
  // A proposal cannot silently move existing read or command access.
  return { ...current, allow: [...current.allow], root: current.root || root.trim(), create: true }
}
export type ToolAction =
  | { kind: 'read' | 'count'; path: string }
  | { kind: 'create'; path: string; body: string; source?: number; language: 'zh-CN' | 'en' }
  | { kind: 'skill'; path: string; model: string; agent: string; role: string; input: string }
  | { kind: 'list' }
  | { kind: 'call'; name: string; arguments: unknown }
export type ToolKind = ToolAction['kind']
export interface Preview {
  id: number
  ticket: string
  kind: ToolKind
  target: string
  details: string
  source?: number | null
}
export interface ToolRun {
  id: number
  kind: ToolKind
  target: string
  state: 'preview' | 'running' | 'cancelled' | 'interrupted' | 'failed' | 'succeeded'
  bytes: number | null
  digest: string | null
  updated: number
  reason: string
}
export type ToolCommand =
  | { kind: 'policy' }
  | { kind: 'configure'; revision: number; grants: Grants }
  | { kind: 'history'; task: number }
  | { kind: 'preview'; task: number; revision: number; policy: number; action: ToolAction }
  | { kind: 'approve'; id: number; ticket: string }
  | { kind: 'cancel'; id: number }
export type ToolResponse<C extends ToolCommand> = {
  policy: Policy
  configure: Policy
  history: ToolRun[]
  preview: Preview
  approve: string | CreatedFile
  cancel: null
}[C['kind']]
export const toolLabels = {
  read: 'toolRead',
  create: 'toolCreate',
  count: 'toolCount',
  skill: 'toolSkill',
  list: 'toolList',
  call: 'toolCall',
} as const
export const runLabels = {
  preview: 'toolPreview',
  running: 'toolRunning',
  cancelled: 'canceled',
  interrupted: 'interruptedAlt',
  failed: 'failedAlt',
  succeeded: 'toolSucceeded',
} as const
const errors = {
  receiptMissing: 'toolReceiptMissing',
  stopped: 'toolStopped',
  disabled: 'toolDisabled',
  invalid: 'toolInvalid',
  folder: 'toolFolderError',
  file: 'toolFileError',
  exists: 'toolExists',
  limit: 'toolLimit',
  stale: 'toolStale',
  busy: 'toolBusy',
  cancelled: 'toolCancelled',
  timeout: 'toolTimeout',
  command: 'toolCommandError',
  network: 'toolNetwork',
  protocol: 'toolProtocol',
  tool: 'toolRejected',
  storage: 'toolStorage',
} as const
export function toolError(value: unknown) {
  return tr(
    typeof value === 'string' && Object.hasOwn(errors, value)
      ? errors[value as keyof typeof errors]
      : 'toolStorage',
  )
}
export function permitted(grants: Grants): ToolKind[] {
  const kinds: ToolKind[] = []
  for (const name of ['read', 'create', 'count', 'skill'] as const)
    if (grants[name]) kinds.push(name)
  if (grants.endpoint) {
    kinds.push('list')
    if (grants.allow.length) kinds.push('call')
  }
  return kinds
}
