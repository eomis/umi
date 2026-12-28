import { dayKey, type CalendarItem, type CalendarEntry } from './domain'

function wall(date: Date) {
  return dayKey(date) + 'T' + date.toTimeString().slice(0, 5)
}
function localStart(line: string) {
  const parsed =
    /^DTSTART(?:;TZID="?([a-z0-9_+./-]+)"?|;VALUE=DATE(?:-TIME)?)?:(\d{4})(\d\d)(\d\d)(?:T(\d\d)(\d\d)(\d\d)(Z)?)?$/i.exec(
      line,
    )
  if (!parsed) throw Error()
  const [, zone, y, m, d, h = '00', minute = '00', sec = '00', utc] = parsed
  const stamp = y + '-' + m + '-' + d + 'T' + h + ':' + minute + ':' + sec
  const target = new Date(stamp + 'Z')
  if (!Number(y) || target.toISOString().slice(0, 19) !== stamp || (zone && utc)) throw Error()
  if (!zone && !utc) {
    if (wall(new Date(stamp)) !== stamp.slice(0, 16)) throw Error()
    return stamp.slice(0, 16)
  }
  if (utc) return wall(target)
  const formatter = new Intl.DateTimeFormat('en-CA', {
    timeZone: zone,
    year: 'numeric',
    month: '2-digit',
    day: '2-digit',
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
    hourCycle: 'h23',
  })
  let instant = target.getTime()
  // Resolve the offset at the event, including transitions near midnight.
  for (let i = 0; i < 4; i++) {
    const parts = Object.fromEntries(formatter.formatToParts(instant).map((p) => [p.type, p.value]))
    const observed = Date.parse(
      parts.year +
        '-' +
        parts.month +
        '-' +
        parts.day +
        'T' +
        parts.hour +
        ':' +
        parts.minute +
        ':' +
        parts.second +
        'Z',
    )
    if (observed === target.getTime()) return wall(new Date(instant))
    instant += target.getTime() - observed
  }
  throw Error()
}
function unescapeText(text: string) {
  return text.replace(/\\([Nn,;\\])/g, (_, s: string) => (s.toLowerCase() === 'n' ? ' ' : s)).trim()
}
export function parseCalendar(raw: string) {
  if (raw.length > 2000000) throw Error()
  const lines = raw
    .trim()
    .replace(/\r?\n[ \t]/g, '')
    .split(/\r?\n/)
  if (
    lines[0]?.toUpperCase() !== 'BEGIN:VCALENDAR' ||
    lines.at(-1)?.toUpperCase() !== 'END:VCALENDAR'
  )
    throw Error()
  const events: CalendarItem[] = []
  let event: Map<string, string> | undefined,
    skipped = 0,
    alarm = false
  for (const line of lines) {
    const key = line.split(/[;:]/, 1)[0]!.toUpperCase()
    if (/^BEGIN:VEVENT$/i.test(line)) {
      if (event) throw Error()
      event = new Map()
    } else if (event) {
      if (/^BEGIN:VALARM$/i.test(line)) alarm = true
      else if (/^END:VALARM$/i.test(line)) alarm = false
      else if (/^END:VEVENT$/i.test(line)) {
        if (alarm || events.length + skipped >= 1000) throw Error()
        try {
          const title = unescapeText(event.get('SUMMARY') ?? '')
          const uid = unescapeText(event.get('UID') ?? '')
          if (
            !title ||
            !uid ||
            [...title].length > 180 ||
            [...uid].length > 512 ||
            title.includes('\0') ||
            uid.includes('\0') ||
            ['RRULE', 'RECURRENCE-ID', 'RDATE', 'EXRULE'].some((k) => event!.has(k)) ||
            event.get('STATUS')?.toUpperCase() === 'CANCELLED'
          )
            throw Error()
          const local = localStart(event.get('DTSTART') ?? '')
          events.push({ title, uid, day: local.slice(0, 10), time: local.slice(11) })
        } catch {
          skipped++
        }
        event = undefined
      } else if (!alarm) {
        event.set(key, key === 'DTSTART' ? line : line.slice(line.indexOf(':') + 1))
      }
    }
  }
  if (event || (!events.length && !skipped)) throw Error()
  return { events, skipped }
}
// Only accepted entries reserve their keys. A skipped event may share its other
// key with a later, genuinely new entry. SQLite applies the same rule in order.
export function planImport(dates: CalendarEntry[], events: CalendarItem[]) {
  const uids = new Set(dates.map((d) => d.uid))
  const key = ({ title, day, time }: Pick<CalendarItem, 'title' | 'day' | 'time'>) =>
    day + ' ' + time + ' ' + title
  const starts = new Set(dates.map(key))
  const additions: CalendarItem[] = []
  const duplicates: CalendarItem[] = []
  for (const event of events) {
    const start = key(event)
    if (uids.has(event.uid) || starts.has(start)) {
      duplicates.push(event)
      continue
    }
    uids.add(event.uid)
    starts.add(start)
    additions.push(event)
  }
  return { additions, duplicates }
}
function escapeText(value: string) {
  return value
    .replace(/\\/g, '\\\\')
    .replace(/\r\n?|\n/g, '\\n')
    .replace(/[,;]/g, '\\$&')
}
function fold(line: string) {
  let result = '',
    length = 0
  const encoder = new TextEncoder()
  for (const c of line) {
    const size = encoder.encode(c).length
    if (length + size > 75) {
      result += '\r\n '
      length = 1
    }
    length += size
    result += c
  }
  return result
}
export function exportCalendar(dates: CalendarEntry[], namespace: string) {
  const lines = ['BEGIN:VCALENDAR', 'VERSION:2.0', 'PRODID:-//umi//Calendar//EN']
  const stamp = new Date().toISOString().slice(0, 19).replace(/[-:]/g, '') + 'Z'
  for (const e of dates) {
    const local = e.day + 'T' + e.time
    const date = new Date(local)
    if (wall(date) !== local) throw Error()
    const start = date.toISOString().slice(0, 19).replace(/[-:]/g, '') + 'Z'
    lines.push(
      'BEGIN:VEVENT',
      'UID:' + escapeText(e.uid || namespace + '-' + e.id + '@umi.local'),
      'DTSTAMP:' + stamp,
      'DTSTART:' + start,
      'SUMMARY:' + escapeText(e.title),
      'END:VEVENT',
    )
  }
  return [...lines, 'END:VCALENDAR', ''].map(fold).join('\r\n')
}
