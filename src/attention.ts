import { dayKey, type CalendarEntry, type Workspace } from './domain'

// Both the bell and native reminders use the same eligibility rules.
function reminders(data: Workspace) {
  const active = new Map(
    data.tasks.filter((t) => !t.archived && t.status !== 'done').map((t) => [t.id, t]),
  )
  return data.dates.filter(
    (d) =>
      ['提醒', '截止', '跟进'].includes(d.kind) &&
      !d.acknowledged &&
      (d.task === null ||
        (active.has(d.task) && !(d.kind === '跟进' && active.get(d.task)?.followupPaused))),
  )
}

export function dueEntries(data: Workspace, now: Date) {
  const day = dayKey(now),
    time = now.toTimeString().slice(0, 5)
  return reminders(data)
    .filter((d) => d.day < day || (d.day === day && d.time <= time))
    .sort((a, b) => (a.day + a.time).localeCompare(b.day + b.time))
}

function timestamp(date: CalendarEntry) {
  return Date.parse(date.day + 'T' + (date.time || '00:00')) / 1000
}

// Never send titles, messages or provider data to the notification service.
export function reminderPlan(data: Workspace) {
  return reminders(data)
    .map((date) => ({ id: date.id, due: timestamp(date) }))
    .filter((date) => Number.isSafeInteger(date.due))
}

export function reminderTarget(data: Workspace, id: number, due: number) {
  const date = data.dates.find((d) => d.id === id && timestamp(d) === due)
  if (!date) return { kind: 'inbox' } as const
  if (date.task && data.tasks.some((t) => t.id === date.task))
    return { kind: 'task', id: date.task } as const
  return { kind: 'date', date } as const
}
