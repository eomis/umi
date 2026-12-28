import { createServer } from 'vite'
import assert from 'node:assert/strict'
import { performance } from 'node:perf_hooks'

export async function evaluate(bench) {
  const server = await createServer({
    configFile: false,
    server: { middlewareMode: true, hmr: false, watch: null, ws: false },
    optimizeDeps: { noDiscovery: true },
    cacheDir: '.tools/eval-cache',
  })
  try {
    const { empty, findTasks } = await server.ssrLoadModule('/src/domain.ts')
    const { dueEntries } = await server.ssrLoadModule('/src/attention.ts')
    const { mentionedWorkers } = await server.ssrLoadModule('/src/providers.ts')
    const provider = { type: 'ollama', model: 'fixture' }
    const workers = ['研究员', 'QA-1', 'Writer_2'].map((name) => ({
      name,
      provider,
      enabled: true,
      prompt: 'review',
    }))
    const now = new Date(2030, 5, 1, 12)
    const data = empty()
    for (let id = 1; id <= 1000; id++) {
      data.tasks.push({
        id,
        title: '旅程 ' + id,
        description: '路线#' + id + '/',
        source: id * 10,
        status: id === 2 ? 'done' : 'active',
        archived: id === 3,
        properties: { 航班: 'flight/' + id + '/' },
        checklist: [{ text: 'check/' + id + '/', done: false }],
      })
      data.comments.push({ task: id, body: 'note/' + id + '/' })
      data.dates.push({ id, day: '2030-06-01', time: '12:00', task: id, kind: '提醒' })
    }
    for (let id = 1; id <= 10000; id++)
      data.messages.push({ id, body: '请核对订单和出发地 ticket/' + id + '/' })
    const checks = []
    function check(group, name, read, expected) {
      checks.push({ group, name, read, expected })
    }
    for (const [query, id] of [
      [' U-001 ', 1],
      ['M-997', 997],
      ['路线#345/', 345],
      ['旅程 1000', 1000],
      ['FLIGHT/98/', 98],
      ['check/456/', 456],
      ['note/901/', 901],
      ['ticket/9930/', 993],
      ['ticket/9931/', 0],
      ['U-000', 0],
      ['未知行程', 0],
      ['ticket/10000/', 1000],
    ]) {
      check('search', query, () => findTasks(data, query).map((t) => t.id), id ? [id] : [])
    }
    for (const [name, patch, visible] of [
      ['exact', {}, true],
      ['future', { time: '12:01' }, false],
      ['tomorrow', { day: '2030-06-02' }, false],
      ['past', { day: '2030-05-31', time: '23:59' }, true],
      ['read', { acknowledged: true }, false],
      ['done', { task: 2 }, false],
      ['archived', { task: 3 }, false],
      ['missing', { task: 1001 }, false],
      ['independent', { task: null }, true],
      ['calendar', { kind: '日程' }, false],
      ['deadline', { kind: '截止' }, true],
      ['followUp', { kind: '跟进' }, true],
    ]) {
      const ws = { ...data, dates: [{ ...data.dates[0], ...patch }] }
      check('attention', name, () => dueEntries(ws, now).map((d) => d.id), visible ? [1] : [])
    }
    for (const [message, names, list = workers, sources = [provider]] of [
      ['@研究员 整理', ['研究员']],
      ['@QA-1: check', ['QA-1']],
      ['@Writer_2!', ['Writer_2']],
      ['@研究员 @研究员', ['研究员']],
      ['@QA-1，@研究员', ['研究员', 'QA-1']],
      [' > @研究员', []],
      ['a@QA-1.com', []],
      ['@QA-12', []],
      ['@研究员-test', []],
      ['> @研究员\r\n@QA-1', ['QA-1']],
      ['@研究员', [], workers, []],
      ['@QA-1', [], workers.map((w) => ({ ...w, enabled: false }))],
    ])
      check(
        'mention',
        message,
        () => mentionedWorkers(message, list, sources).map((w) => w.name),
        names,
      )
    const { useActivity } = await server.ssrLoadModule('/src/activity.ts')
    const { effectScope, ref } = await import('vue')
    for (const lane of [0, 2]) {
      for (const event of ['progress', 'success', 'failure', 'stop', 'parallel', 'cancel']) {
        check(
          'recovery',
          lane + '-' + event,
          () => {
            const scope = effectScope()
            try {
              const activity = scope.run(() => useActivity(ref(empty())))
              const old = activity.start(lane, 10)
              activity.stop(lane, 10)
              const retry = activity.start(lane, 11)
              retry.progress('thinking')
              if (event === 'progress') old.progress('delegating')
              if (event === 'success') old.finish(true)
              if (event === 'failure') old.finish(false)
              if (event === 'stop') activity.stop(lane, 10)
              if (event === 'parallel') activity.start(7, 12).finish(false)
              if (event === 'cancel') {
                activity.stop(lane, 11)
                retry.finish(true)
              }
              return activity.forLane(lane)?.motion ?? 'idle'
            } finally {
              scope.stop()
            }
          },
          event === 'cancel' ? 'idle' : 'thinking',
        )
      }
    }
    const results = checks.map(({ group, name, read, expected }) => {
      const actual = read()
      return {
        group,
        name,
        actual,
        expected,
        pass: JSON.stringify(actual) === JSON.stringify(expected),
      }
    })
    if (!bench) return results
    assert.equal(dueEntries(data, now).length, 998)
    function measure(read) {
      for (let i = 0; i < 10; i++) read()
      const samples = Array.from({ length: 100 }, () => {
        const start = performance.now()
        read()
        return performance.now() - start
      }).sort((a, b) => a - b)
      return { p50ms: +samples[49].toFixed(3), p95ms: +samples[94].toFixed(3) }
    }
    const snapshot = JSON.stringify(data)
    return {
      node: process.version,
      platform: process.platform,
      arch: process.arch,
      tasks: data.tasks.length,
      messages: data.messages.length,
      comments: data.comments.length,
      dates: data.dates.length,
      bytes: Buffer.byteLength(snapshot),
      search: measure(() => findTasks(data, 'ticket/10000/')),
      due: measure(() => dueEntries(data, now)),
      parse: measure(() => JSON.parse(snapshot)),
      serialize: measure(() => JSON.stringify(data)),
    }
  } finally {
    await server.close()
  }
}
