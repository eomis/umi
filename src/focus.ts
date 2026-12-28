import type { Message, Overview, Task } from './domain'
import { locale, shortDay } from './i18n'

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

// The host orders every live item. A partial or old workspace may lack IDs,
// so keep any unmatched tasks at the end in their original order.
export function reviewTasks(tasks: Task[], order?: number[]) {
  if (!order) return tasks
  const remaining = new Map(tasks.map((task) => [task.id, task]))
  const result: Task[] = []
  for (const id of order) {
    const task = remaining.get(id)
    if (task) result.push(task)
    remaining.delete(id)
  }
  return result.concat([...remaining.values()])
}

export function sameOverview(saved: Overview, live?: Overview) {
  return (
    !!live &&
    saved.pending === live.pending &&
    saved.active === live.active &&
    saved.overdue === live.overdue &&
    saved.items.length === live.items.length &&
    saved.items.every((item, i) => {
      const current = live.items[i]
      return (
        current?.id === item.id &&
        current.revision === item.revision &&
        current.title === item.title &&
        current.next === item.next &&
        current.reason === item.reason &&
        current.date?.id === item.date?.id &&
        current.date?.day === item.date?.day &&
        current.date?.time === item.date?.time &&
        current.date?.kind === item.date?.kind
      )
    })
  )
}

export function reviewDay(date: Date, today: string) {
  return String(date.getFullYear()) === today.slice(0, 4)
    ? shortDay(date)
    : date.toLocaleDateString(locale.value, { year: 'numeric', month: 'short', day: 'numeric' })
}
