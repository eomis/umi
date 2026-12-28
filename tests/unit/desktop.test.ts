import { expect, it } from 'vitest'
import { dueEntries, reminderPlan, reminderTarget } from '../../src/attention'
import { empty } from '../../src/domain'
import { story } from '../../src/example'

const date = {
  id: 31,
  title: 'Private text',
  day: '2026-05-02',
  time: '09:30',
  kind: '提醒',
  task: null,
}

it('schedules future dates in local time without exposing titles or inactive tasks', () => {
  const data = empty()
  const task = story().tasks[0]!
  data.tasks = [
    { ...task, id: 1, status: 'done' },
    { ...task, id: 2, archived: true },
    { ...task, id: 3, status: 'active', archived: false },
  ]
  data.dates = [
    date,
    { ...date, id: 32, task: 1 },
    { ...date, id: 33, task: 2 },
    { ...date, id: 34, task: 3, kind: '跟进' },
    { ...date, id: 35, kind: '截止', time: '' },
    { ...date, id: 36, acknowledged: true },
    { ...date, id: 37, kind: '日程' },
    { ...date, id: 38, task: 4 },
    { ...date, id: 39, time: 'bad' },
  ]
  const due = new Date(2026, 4, 2, 9, 30).getTime() / 1000
  expect(reminderPlan(data)).toEqual([
    { id: 31, due },
    { id: 34, due },
    { id: 35, due: new Date(2026, 4, 2).getTime() / 1000 },
  ])
})

it('routes a click using current data, including a completed check-in and stale links', () => {
  const data = empty()
  data.tasks = [{ ...story().tasks[0]!, id: 3 }]
  data.dates = [date, { ...date, id: 32, task: 3, acknowledged: true }]
  const due = reminderPlan(data)[0]!.due
  expect(reminderTarget(data, 31, due)).toEqual({ kind: 'date', date })
  expect(reminderTarget(data, 32, due)).toEqual({ kind: 'task', id: 3 })
  for (const id of [0, 100]) expect(reminderTarget(data, id, due)).toEqual({ kind: 'inbox' })
  expect(reminderTarget(data, 31, due + 60)).toEqual({ kind: 'inbox' })
})

it('the overview and desktop plan pause only linked follow-ups and preserve overdue dates', () => {
  const data = empty()
  const task = {
    ...story().tasks[0]!,
    id: 1,
    status: 'active' as const,
    archived: false,
    followupPaused: true,
  }
  data.tasks = [task, { ...task, id: 2, followupPaused: false }]
  data.dates = [
    { ...date, id: 1, kind: '跟进', task: 1 },
    { ...date, id: 2, kind: '提醒', task: 1 },
    { ...date, id: 3, kind: '截止', task: 1 },
    { ...date, id: 4, kind: '跟进', task: 2 },
    { ...date, id: 5, kind: '跟进', task: null },
  ]
  const check = (ids: number[]) => {
    expect(reminderPlan(data).map((d) => d.id)).toEqual(ids)
    expect(dueEntries(data, new Date(2026, 4, 2, 9, 30)).map((d) => d.id)).toEqual(ids)
  }
  check([2, 3, 4, 5])
  task.followupPaused = false
  check([1, 2, 3, 4, 5])
})
