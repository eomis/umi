import type { CalendarEntry, Message, Task } from './domain'

// Index only the rendered page. An explicit link takes precedence over the source.
export function linkMessages(tasks: Task[], visible: Message[]) {
  const index = new Map(tasks.map((t) => [t.id, t]))
  const sources = new Map<number, Task>()
  for (const task of tasks) if (task.source !== null) sources.set(task.source, task)
  const linked = new Map<number, Task>()
  for (const m of visible) {
    const task = (m.task !== null ? index.get(m.task) : undefined) ?? sources.get(m.id)
    if (task) linked.set(m.id, task)
  }
  return linked
}

// Acknowledging a reminder dismisses it. Acknowledging a deadline does not complete the task.
export function rankForReview(tasks: Task[], dates: CalendarEntry[], today: string, time: string) {
  const relevant = new Map<number, CalendarEntry>()
  const moment = today + time
  for (const d of dates) {
    if (d.task === null) continue
    if (d.kind !== '截止' && (d.acknowledged || (d.kind === '日程' && d.day + d.time < moment)))
      continue
    const current = relevant.get(d.task)
    if (!current || priority(d) < priority(current)) relevant.set(d.task, d)
  }
  function priority(d: CalendarEntry) {
    const at = d.day + d.time
    return (at < moment && d.kind === '截止' ? '0' : '1') + at + (d.kind === '截止' ? '0' : '1')
  }
  return tasks
    .filter((t) => t.status === 'mine' && !t.archived)
    .map((t) => {
      const date = relevant.get(t.id)
      return { t, date, overdue: !!date && date.kind === '截止' && date.day + date.time < moment }
    })
    .sort(
      (a, b) =>
        (a.date ? priority(a.date) : 'z').localeCompare(b.date ? priority(b.date) : 'z') ||
        Number(b.t.pinned) - Number(a.t.pinned),
    )
}
