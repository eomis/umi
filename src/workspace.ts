import { tr, label } from './i18n'
import { availableSources, sameConnection, mentionedWorkers } from './providers'
import { example, workers, sources } from './prefs'
import { inject, provide, type InjectionKey } from 'vue'
import { computed, ref, watch } from 'vue'
import {
  empty,
  type Action,
  type ImportSummary,
  type JobCommand,
  type Provider,
  type Tool,
  type Worker,
} from './domain'
import { desktop } from './native'
import { useActivity } from './activity'
export function useWorkspace() {
  const data = ref(empty()),
    error = ref(''),
    ready = ref(false),
    writing = ref(false),
    thinking = ref(false)
  const activity = useActivity(data)
  const tools = ref<Tool[]>([]),
    source = ref<Provider | null>(null),
    scanning = ref(false)
  const disconnected = computed(() => {
    const p = source.value
    return (
      (p?.type === 'claude' ||
        p?.type === 'codex' ||
        p?.type === 'codebuddy' ||
        p?.type === 'antigravity') &&
      !tools.value.some((t) => t.path === p.path && t.supported)
    )
  })
  const fail = (e: unknown) => {
    error.value = typeof e === 'string' ? label(e) : tr('couldNotReadLocalDataStartUmi')
  }
  if (!example)
    try {
      const p = JSON.parse(localStorage.getItem('umi.provider') || 'null')
      if (
        ((p?.type === 'claude' ||
          p?.type === 'codex' ||
          p?.type === 'codebuddy' ||
          p?.type === 'antigravity') &&
          typeof p.path === 'string') ||
        (p?.type === 'openai' && typeof p.base === 'string' && typeof p.model === 'string') ||
        (p?.type === 'ollama' && typeof p.model === 'string')
      )
        source.value = p
    } catch {
      error.value = tr('chooseAConnectionAgain')
    }
  watch(source, (p) => {
    if (example) return
    try {
      localStorage.setItem('umi.provider', JSON.stringify(p))
    } catch {
      error.value = tr('thisConnectionIsOnlySavedForThis')
    }
  })
  // Track only user cancellations, so a late provider error does not replace them.
  const stopped = new Set<string>()
  let generation = 0
  async function load() {
    if (example) {
      if (!ready.value) data.value = (await import('./example')).story()
      ready.value = true
      return
    }
    const ticket = ++generation
    try {
      const result = await desktop.read()
      if (ticket === generation) {
        data.value = { ...empty(), ...result }
        ready.value = true
      }
    } catch (e) {
      fail(e)
    }
  }
  const routing = computed(() => {
    const list = availableSources(sources.value, tools.value)
    return {
      main: disconnected.value ? null : source.value,
      workers: workers.value.filter(
        (w) => w.enabled && list.some((p) => sameConnection(p, w.provider)),
      ),
    }
  })
  let synced = false
  function sync() {
    if (!synced || example) return
    void desktop.sync(routing.value, () => void load()).catch(fail)
  }
  watch(routing, sync, { deep: true })
  const jobs = computed(
    () => data.value.jobs?.filter((j) => !['succeeded', 'cancelled'].includes(j.state)) ?? [],
  )
  async function job(command: JobCommand) {
    if (writing.value || !ready.value || example) return false
    writing.value = true
    error.value = ''
    try {
      await desktop.job(command, routing.value)
      await load()
      sync()
      return true
    } catch (e) {
      fail(e)
      await load()
      return false
    } finally {
      writing.value = false
    }
  }
  async function scan() {
    if (example) return
    scanning.value = true
    try {
      tools.value = await desktop.discover()
    } catch {
      error.value = tr('couldNotDetectLocalTools')
    } finally {
      scanning.value = false
      if (!synced) {
        synced = true
        sync()
      }
    }
  }
  function change(
    action: Extract<Action, { kind: 'importCalendar' }>,
  ): Promise<ImportSummary | undefined>
  function change(action: Exclude<Action, { kind: 'importCalendar' }>): Promise<number | undefined>
  async function change(action: Action) {
    if (writing.value || !ready.value) return
    writing.value = true
    error.value = ''
    try {
      if (example) return (await import('./example')).applyExample(data.value, action)
      const interrupted =
        action.kind === 'stop'
          ? data.value.pending?.find((r) => r.id === action.id && r.state === 'running')
          : undefined
      const id = await desktop.apply(
        action,
        !!source.value && (action.kind === 'note' || action.kind === 'comment'),
      )
      if (interrupted) {
        stopped.add(interrupted.lane + '/' + interrupted.input)
        activity.stop(interrupted.lane, interrupted.input)
      }
      await load()
      return id
    } catch (e) {
      fail(e)
      await load()
    } finally {
      writing.value = false
    }
  }
  function team(text: string) {
    text = text.split('\n\n引用资料《')[0] ?? ''
    const list = availableSources(sources.value, tools.value)
    const named = mentionedWorkers(text, workers.value, list)
    if (named.length || text.includes('@')) return named
    return workers.value.filter(
      (w) => w.enabled && w.automatic && list.some((p) => sameConnection(p, w.provider)),
    )
  }
  async function ask(id: number, p: Provider) {
    if (example || thinking.value) return
    const run = activity.start(0, id)
    thinking.value = true
    error.value = ''
    try {
      await desktop.respond(
        id,
        p,
        team(data.value.messages.find((m) => m.id === id)?.body ?? ''),
        run.progress,
      )
      run.finish(true)
    } catch (e) {
      run.finish(false)
      if (!stopped.has('0/' + id)) fail(e)
    } finally {
      stopped.delete('0/' + id)
      await load()
      thinking.value = false
    }
  }
  const busy = ref<number[]>([])
  async function respondComment(task: number, comment: number, p: Provider, agents: Worker[]) {
    if (example) return
    const run = activity.start(task, comment)
    busy.value.push(task)
    try {
      await desktop.runComment(
        task,
        comment,
        p,
        agents.length
          ? agents
          : team(data.value.comments.find((c) => c.id === comment)?.body ?? ''),
        run.progress,
      )
      run.finish(true)
    } catch (e) {
      run.finish(false)
      if (!stopped.has(task + '/' + comment)) fail(e)
    } finally {
      stopped.delete(task + '/' + comment)
      await load()
      busy.value = busy.value.filter((n) => n !== task)
    }
  }
  let updating = false
  async function refreshActivity() {
    if (example || updating || writing.value) return
    const ticket = generation
    updating = true
    try {
      const rows = await desktop.pending()
      if (ticket === generation && !writing.value) data.value.pending = rows
    } catch (e) {
      fail(e)
    } finally {
      updating = false
    }
  }
  let checking = false
  async function reviewDue() {
    if (checking || example || !ready.value || writing.value || thinking.value || busy.value.length)
      return
    checking = true
    try {
      if (await desktop.reviewDue()) await load()
    } catch (e) {
      fail(e)
    } finally {
      checking = false
    }
  }
  const ws = {
    activity,
    job,
    jobs,
    reviewDue,
    refreshActivity,
    busy,
    respondComment,
    data,
    error,
    ready,
    writing,
    thinking,
    source,
    tools,
    scanning,
    disconnected,
    load,
    scan,
    change,
    ask,
  }
  provide(key, ws)
  return ws
}
const key: InjectionKey<ReturnType<typeof useWorkspace>> = Symbol('workspace')
export function workspace() {
  const ws = inject(key)
  if (!ws) throw new Error('Workspace provider is missing')
  return ws
}
