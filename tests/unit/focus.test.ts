import { it, expect } from 'vitest'
import { linkMessages, rankForReview } from '../../src/focus'
import { story } from '../../src/example'

it('keeps an overdue decision in view after acknowledgement without reviving stale events', () => {
  const db = story()
  const tasks = Array.from({ length: 5 }, (_, id) => ({
    ...db.tasks[0]!,
    id: id + 1,
    status: 'mine' as const,
    archived: id === 4,
  }))
  const event = { ...db.dates[0]!, day: '2026-03-15', time: '08:00' }
  const dates = [
    { ...event, task: 1, kind: '日程' },
    { ...event, task: 2, kind: '提醒', acknowledged: true },
    { ...event, task: 3, kind: '截止', time: '16:00' },
    { ...event, task: 4, kind: '提醒', day: '2026-03-10' },
    { ...event, task: 4, kind: '截止', day: '2026-03-14', acknowledged: true },
    { ...event, task: 5, kind: '截止' },
  ]
  const items = rankForReview(tasks, dates, '2026-03-15', '12:00')
  expect(items.map((i) => i.t.id)).toEqual([4, 3, 1, 2])
  expect(items.filter((i) => i.overdue).map((i) => i.date?.day)).toEqual(['2026-03-14'])
  expect(items.slice(2).every((i) => !i.date)).toBe(true)
  expect(rankForReview(tasks, dates, '2026-03-15', '16:01')[1]?.overdue).toBe(true)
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
