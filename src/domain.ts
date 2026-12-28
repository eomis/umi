import { tr, locale } from './i18n'
export const states = {
  get mine() {
    return tr('needsMyInput')
  },
  get active() {
    return tr('inProgressAlt')
  },
  get waiting() {
    return tr('waiting')
  },
  get done() {
    return tr('completed')
  },
} as const
export type Status = keyof typeof states
interface Fields {
  properties?: Record<string, string>
  checklist?: { text: string; done: boolean }[]
}
export interface Task extends Fields {
  id: number
  title: string
  status: Status
  revision: number
  source: number | null
  updated: number
  pinned: boolean
  space: number | null
  description: string
  parent: number | null
  archived: boolean
  followupPaused?: boolean
}
export interface Worker {
  automatic?: boolean
  resume?: boolean
  name: string
  prompt: string
  enabled: boolean
  provider: Provider
}
export interface ReviewItem {
  id: number
  revision: number
  title: string
  next: string
  reason: 'overdue' | 'date' | 'pinned' | 'recent'
  date: Pick<CalendarEntry, 'id' | 'kind' | 'day' | 'time'> | null
}
export interface Overview {
  pending: number
  active: number
  overdue: number
  items: ReviewItem[]
}
export interface Run {
  overview?: Overview
  date?: number | null
  document?: number | null
  source: string
  elapsed: number
  input: number
  outcome: string
}
export interface Comment {
  run?: Run | null
  receipt?: number | null
  undone?: boolean
  role: 'user' | 'assistant'
  id: number
  task: number
  body: string
  created: number
}
export interface Message {
  run?: Run | null
  task: number | null
  receipt: number | null
  undone: boolean
  id: number
  role: 'user' | 'assistant'
  body: string
  created: number
}
export type CalendarItem = { uid: string; day: string; time: string; title: string }
export type ImportSummary = { count: number; first: string | null }
export interface CalendarEntry {
  uid?: string | null
  acknowledged?: boolean
  id: number
  title: string
  day: string
  time: string
  kind: string
  task: number | null
}
export interface Material {
  image?: boolean
  id: number
  title: string
  body: string
  kind: string
  task: number | null
  created: number
}
export type MemoryUsage = 'always' | 'relevant' | 'paused'
export type MemoryCategory = 'user' | 'memory'
export interface Pattern {
  id: number
  category: MemoryCategory
  body: string
  evidence: number[]
}
export interface Memory {
  evidence?: number[]
  category: MemoryCategory
  usage: MemoryUsage
  id: number
  body: string
  message: number | null
}
export interface Pending {
  id: number
  lane: number
  input: number
  state: 'queued' | 'running' | 'failed' | 'interrupted'
  stage: string
  source: string
  attempt: number
}
export const jobStates = {
  get queued() {
    return tr('queued')
  },
  get running() {
    return tr('running')
  },
  get prepared() {
    return tr('readyToSave')
  },
  get paused() {
    return tr('pausedAlt')
  },
  get failed() {
    return tr('failedAlt')
  },
  get interrupted() {
    return tr('interruptedAlt')
  },
  get cancelled() {
    return tr('canceled')
  },
  get succeeded() {
    return tr('fileCreated')
  },
}
export interface Job {
  id: number
  task: number
  input: number
  due: number
  agent: string
  state: keyof typeof jobStates
  attempt: number
  reason: string
  preview: string | null
}
export type JobCommand =
  | {
      kind: 'submit'
      task: number
      revision: number
      body: string
      agent: string
      due: number | null
    }
  | { kind: 'accept' | 'retry' | 'cancel'; id: number; attempt: number }
export interface Workspace {
  review?: Overview & { order: number[]; validThrough?: string | null }
  jobs?: Job[]
  learning: boolean
  patterns: Pattern[]
  pending?: Pending[]
  spaces: { id: number; name: string }[]
  dates: CalendarEntry[]
  docs: Material[]
  memories: Memory[]
  tasks: Task[]
  comments: Comment[]
  messages: Message[]
}
export type Action =
  | { kind: 'learning'; enabled: boolean }
  | { kind: 'dismissPattern'; id: number }
  | { kind: 'stop'; id: number; attempt: number }
  | { kind: 'acknowledge'; id: number; day: string; time: string }
  | {
      kind: 'create'
      status?: Status
      title: string
      source: number | null
      space?: number
      description?: string
      parent?: number
    }
  | (Fields & {
      kind: 'edit'
      id: number
      revision: number
      title: string
      status: Status
      space?: number
      pinned?: boolean
      description?: string
      archived?: boolean
    })
  | { kind: 'followup'; id: number; revision: number; paused: boolean }
  | { kind: 'comment'; id: number; revision: number; body: string }
  | { kind: 'note'; body: string; task?: number }
  | { kind: 'undo'; id: number }
  | { kind: 'space'; name: string; id?: number }
  | {
      kind: 'date'
      id?: number
      title: string
      day: string
      time: string
      category: string
      task: number | null
    }
  | { kind: 'importCalendar'; events: CalendarItem[] }
  | {
      kind: 'document'
      image?: string
      title: string
      body: string
      category: string
      task: number | null
    }
  | { kind: 'memory'; category?: MemoryCategory; id?: number; body: string; usage?: MemoryUsage }
  | { kind: 'remove'; entity: 'date' | 'memory'; id: number }
export type Effort =
  'none' | 'minimal' | 'low' | 'medium' | 'high' | 'xhigh' | 'max' | 'ultra' | 'persistent'
export type Provider =
  | { type: 'openai'; base: string; model: string; effort?: Effort }
  | {
      type: 'codex' | 'codebuddy' | 'claude' | 'antigravity'
      path: string
      model?: string
      effort?: Effort
    }
  | { type: 'ollama'; model: string }
export interface Tool {
  name: string
  path: string
  supported: boolean
  detail: string
  detected: boolean
  version?: string
}
export const empty = (): Workspace => ({
  tasks: [],
  comments: [],
  messages: [],
  spaces: [],
  dates: [],
  docs: [],
  memories: [],
  learning: true,
  patterns: [],
})
const taskPrefix = 'U'
// Only search accepts the original 0.6 prefix. Display always uses umi.
const searchablePrefixes = [taskPrefix, 'M']
export const taskNumber = (id: number) => taskPrefix + '-' + String(id).padStart(3, '0')
export function findTasks(ws: Workspace, query: string) {
  const q = query.trim().toLowerCase()
  if (!q) return ws.tasks
  const matches = (text: string) => text.toLowerCase().includes(q)
  const ids = new Set(ws.comments.filter((c) => matches(c.body)).map((c) => c.task))
  const origins = new Set(ws.messages.filter((m) => matches(m.body)).map((m) => m.id))
  return ws.tasks.filter(
    (t) =>
      ids.has(t.id) ||
      matches(t.title) ||
      matches(t.description) ||
      Object.entries(t.properties ?? {}).some(([k, v]) => matches(k) || matches(v)) ||
      t.checklist?.some((x) => matches(x.text)) ||
      searchablePrefixes.some(
        (prefix) =>
          matches(prefix + '-' + t.id) || matches(prefix + '-' + String(t.id).padStart(3, '0')),
      ) ||
      (t.source !== null && origins.has(t.source)),
  )
}
export function itemTitle(input: string) {
  return Array.from(input.trim().split(/\r?\n/)[0] ?? '')
    .slice(0, 90)
    .join('')
}
export const formatTime = (seconds: number) =>
  new Intl.DateTimeFormat(locale.value, {
    month: 'numeric',
    day: 'numeric',
    hour: '2-digit',
    minute: '2-digit',
    hour12: false,
  }).format(seconds * 1000)
export function sourceName(p: Provider | null) {
  return (
    p?.model ||
    (p?.type === 'antigravity'
      ? 'Antigravity CLI'
      : p?.type === 'claude'
        ? 'Claude Code'
        : p?.type === 'codex'
          ? 'Codex CLI'
          : p?.type === 'codebuddy'
            ? 'CodeBuddy CLI'
            : tr('notesOnly'))
  )
}

export const dayKey = (d: Date) =>
  [
    d.getFullYear(),
    String(d.getMonth() + 1).padStart(2, '0'),
    String(d.getDate()).padStart(2, '0'),
  ].join('-')
export const displayDay = (key: string) =>
  new Date(key + 'T12:00').toLocaleDateString(locale.value, { month: 'numeric', day: 'numeric' })
export const statuses = Object.keys(states) as Status[]
export const spaceName = (data: Workspace, id: number | null) =>
  data.spaces.find((s) => s.id === id)?.name ?? tr('noSpace')
export type SettingsPage = 'model' | 'agent' | 'memory' | 'auth'
