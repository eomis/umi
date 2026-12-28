import { it, expect } from 'vitest'
import { linkMessages, reviewDay, reviewTasks, sameOverview } from '../../src/focus'
import { story } from '../../src/example'
import { language, systemReply } from '../../src/i18n'
import type { Overview } from '../../src/domain'
import fixture from '../fixtures/overview.json' with { type: 'json' }

it('uses the host order and keeps any extra tasks accessible', () => {
  const tasks = story().tasks.slice(0, 4).reverse()
  expect(reviewTasks(tasks, fixture.order).map((t) => t.id)).toEqual([1, 3, 4, 2])
  expect(reviewTasks(tasks, [1, 99, 1]).map((t) => t.id)).toEqual([1, 4, 3, 2])
  expect(reviewTasks(tasks)).toBe(tasks)
})

it('distinguishes time, task edits and rank changes without mutating history', () => {
  const saved = fixture.answer.run.overview as Overview
  const live = structuredClone(saved)
  expect(sameOverview(saved, live)).toBe(true)
  expect(sameOverview(saved, undefined)).toBe(false)
  live.items[0]!.date!.time = '14:00'
  expect(sameOverview(saved, live)).toBe(false)
  live.items[0]!.date!.time = '08:00'
  live.items.reverse()
  expect(sameOverview(saved, live)).toBe(false)
  live.items.reverse()
  live.items[1]!.revision++
  expect(sameOverview(saved, live)).toBe(false)
  expect(saved.items[0]!.date!.time).toBe('08:00')
})

it('shows the year only for dates outside the current year in both locales', () => {
  try {
    for (const lang of ['zh-CN', 'en'] as const) {
      language.value = lang
      expect(reviewDay(new Date(2020, 11, 31), '2026-01-01')).toContain('2020')
      expect(reviewDay(new Date(2026, 11, 31), '2026-01-01')).not.toContain('2026')
    }
    expect(systemReply('有 3 件事等你处理。其中 2 件已逾期。另有 1 件正在进行。')).toBe(
      '3 tasks need your attention. 2 are overdue. In progress: 1.',
    )
    expect(systemReply(fixture.answer.body)).toBe('4 tasks need your attention. One is overdue.')
  } finally {
    language.value = 'system'
  }
})

it('only indexes visible messages, preferring an explicit task link', () => {
  const db = story()
  const tasks = db.tasks.map((t, i) => ({ ...t, source: i + 1 }))
  const links = linkMessages(tasks, [
    { ...db.messages[0]!, id: 1, task: tasks[1]!.id },
    { ...db.messages[1]!, id: 2, task: null },
  ])
  expect([...links.values()]).toEqual([tasks[1], tasks[1]])
})
