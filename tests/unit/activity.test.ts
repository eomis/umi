import { expect, it, vi } from 'vitest'
import { ref, effectScope, nextTick } from 'vue'
import { useActivity } from '../../src/activity'
import { empty, type Job } from '../../src/domain'

it('停止和旧 Channel 的事件不影响新尝试及并行事项', () => {
  const scope = effectScope()
  const a = scope.run(() => useActivity(ref(empty())))!
  const old = a.start(0, 1),
    other = a.start(4, 17)
  old.progress('thinking')
  other.progress('delegating')
  expect(a.overall.value?.motion).toBe('thinking')
  expect(a.forLane(4)?.motion).toBe('working')
  a.stop(0, 1)
  expect(a.overall.value?.lane).toBe(4)
  const retry = a.start(0, 1)
  retry.progress('thinking')
  old.progress('inspecting')
  old.finish(true)
  expect(a.forLane(0)?.motion).toBe('thinking')
  retry.progress('inspecting')
  expect(a.forLane(0)?.motion).toBe('reading')
  retry.finish(false)
  expect(a.forLane(0)?.motion).toBe('blocked')
  other.finish(true)
  expect(a.forLane(4)?.motion).toBe('done')
  scope.stop()
})

it('定时执行只在运行时动，核对前不点头，已有结果不回放', async () => {
  vi.useFakeTimers()
  const data = ref(empty())
  const scope = effectScope()
  try {
    const a = scope.run(() => useActivity(data))!
    const update = async (state: Job['state']) => {
      data.value.jobs = [
        {
          id: 1,
          task: 6,
          input: 2,
          due: 100,
          attempt: 1,
          agent: '',
          reason: state === 'prepared' ? 'review' : '',
          state,
          preview: null,
        },
      ]
      await nextTick()
      return a.forLane(6)?.motion
    }
    for (const state of [
      'succeeded',
      'queued',
      'failed',
      'paused',
      'cancelled',
      'interrupted',
    ] as const)
      expect(await update(state)).toBeUndefined()
    expect(await update('running')).toBe('working')
    expect(await update('prepared')).toBe('waiting')
    expect(await update('succeeded')).toBe('done')
    vi.advanceTimersByTime(1400)
    expect(await update('succeeded')).toBeUndefined()
  } finally {
    scope.stop()
    vi.useRealTimers()
  }
})
