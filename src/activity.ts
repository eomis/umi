import { tr } from './i18n'
import { computed, onScopeDispose, shallowReactive, watch, type Ref } from 'vue'
import type { Workspace } from './domain'

export type Motion = 'idle' | 'thinking' | 'working' | 'done'
export type AgentPhase = 'thinking' | 'inspecting' | 'delegating'
interface Activity {
  motion: Motion
  label: string
  lane: number
}
const phases: Record<AgentPhase, Pick<Activity, 'motion' | 'label'>> = {
  thinking: {
    motion: 'thinking',
    get label() {
      return tr('thinking')
    },
  },
  inspecting: {
    motion: 'working',
    get label() {
      return tr('readingTask')
    },
  },
  delegating: {
    motion: 'working',
    get label() {
      return tr('agentWorking')
    },
  },
}

// One foreground request per conversation or task. Only a successful commit
// may start the single nod. Timers never advance the actual execution phase.
export function useActivity(data: Ref<Workspace>) {
  const calls = shallowReactive(new Map<number, Activity & { input: number; token: symbol }>())
  const nods = shallowReactive(new Map<number, Activity>())
  const timers = new Map<number, ReturnType<typeof setTimeout>>()
  function clear(lane: number) {
    clearTimeout(timers.get(lane))
    timers.delete(lane)
    nods.delete(lane)
  }
  function nod(lane: number) {
    clear(lane)
    nods.set(lane, {
      lane,
      motion: 'done',
      get label() {
        return tr('completed')
      },
    })
    timers.set(
      lane,
      setTimeout(() => clear(lane), 600),
    )
  }
  function start(lane: number, input: number) {
    clear(lane)
    const token = Symbol()
    calls.set(lane, {
      token,
      lane,
      input,
      motion: 'idle',
      get label() {
        return tr('preparing')
      },
    })
    return {
      progress(phase: AgentPhase) {
        if (calls.get(lane)?.token !== token) return
        calls.set(lane, { lane, input, token, ...phases[phase] })
      },
      finish(success: boolean) {
        if (calls.get(lane)?.token !== token) return
        calls.delete(lane)
        if (success) nod(lane)
      },
    }
  }
  function stop(lane: number, input: number) {
    if (calls.get(lane)?.input === input) calls.delete(lane)
  }
  // The scheduler sends snapshots after each transaction. Never replay an
  // existing result on cold start, or celebrate a draft awaiting confirmation.
  watch(
    () => data.value.jobs,
    (jobs, prior) => {
      if (!prior || !jobs) return
      const open = new Set(
        prior.filter((j) => j.state !== 'succeeded' && j.state !== 'cancelled').map((j) => j.id),
      )
      for (const j of jobs) if (j.state === 'succeeded' && open.has(j.id)) nod(j.task)
    },
  )
  const running = computed(() => data.value.jobs?.filter((j) => j.state === 'running') ?? [])
  const scheduled = (task: number): Activity => ({
    lane: task,
    motion: 'working',
    get label() {
      return tr('creatingFile')
    },
  })
  function forLane(lane: number): Activity | undefined {
    return (
      calls.get(lane) ??
      (running.value.some((j) => j.task === lane) ? scheduled(lane) : nods.get(lane))
    )
  }
  const overall = computed<Activity | undefined>(() => {
    const job = running.value[0]
    return (
      calls.get(0) ??
      calls.values().next().value ??
      (job ? scheduled(job.task) : (nods.get(0) ?? nods.values().next().value))
    )
  })
  onScopeDispose(() => {
    for (const timer of timers.values()) clearTimeout(timer)
    timers.clear()
    calls.clear()
    nods.clear()
  })
  return { start, stop, forLane, overall, calls }
}
