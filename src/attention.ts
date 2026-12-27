import { dayKey, type Workspace } from './domain'

// A local check, never a reason to call an external provider.
export function dueEntries(data: Workspace, now: Date) {
  const day = dayKey(now),
    time = now.toTimeString().slice(0, 5)
  const active = new Set(
    data.tasks.filter((t) => !t.archived && t.status !== 'done').map((t) => t.id),
  )
  return data.dates
    .filter(
      (d) =>
        ['提醒', '截止', '跟进'].includes(d.kind) &&
        !d.acknowledged &&
        (d.task === null || active.has(d.task)) &&
        (d.day < day || (d.day === day && d.time <= time)),
    )
    .sort((a, b) => (a.day + a.time).localeCompare(b.day + b.time))
}
