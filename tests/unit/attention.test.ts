import { expect, it } from 'vitest'
import { empty } from '../../src/domain'
import { dueEntries } from '../../src/attention'
import { story } from '../../src/example'
it('只显示本地时间已到的提醒，过滤已读、完成、归档和未到时间的条目', () => {
  const db = empty()
  const task = story().tasks[0]!
  db.tasks = [
    { ...task, id: 1, status: 'done' },
    { ...task, id: 2, archived: true },
    { ...task, id: 3, status: 'active', archived: false },
  ]
  const date = { title: '跟进', day: '2026-01-01', time: '09:30', kind: '提醒', task: null }
  db.dates = [
    { ...date, id: 1, kind: '日程' },
    { ...date, id: 2, acknowledged: true },
    { ...date, id: 3, task: 1 },
    { ...date, id: 4, task: 2 },
    { ...date, id: 5, task: 3, kind: '跟进' },
    { ...date, id: 6, time: '09:31' },
    { ...date, id: 7, day: '2025-12-31', kind: '截止' },
  ]
  expect(dueEntries(db, new Date(2026, 0, 1, 9, 30)).map((d) => d.id)).toEqual([7, 5])
})
