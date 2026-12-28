import { describe, expect, it } from 'vitest'
import { planImport, parseCalendar, exportCalendar } from '../../src/calendar'
import { compareLines, previewText, readAttachment } from '../../src/library'

describe('local calendar', () => {
  function source(start: string, extra = '') {
    return [
      'BEGIN:VCALENDAR',
      'VERSION:2.0',
      'BEGIN:VEVENT',
      'UID:a',
      'SUMMARY:Review\\, A',
      start,
      extra,
      'END:VEVENT',
      'END:VCALENDAR',
    ].join('\r\n')
  }
  it('converts IANA starts across DST to the same instant as UTC', () => {
    for (const [day, utc] of [
      ['20260110', '140000'],
      ['20260710', '130000'],
    ]) {
      expect(parseCalendar(source('DTSTART;TZID=America/New_York:' + day + 'T090000'))).toEqual(
        parseCalendar(source('DTSTART:' + day + 'T' + utc + 'Z')),
      )
    }
  })
  it('skips invalid, nonexistent and recurring starts', () => {
    for (const date of [
      'DTSTART:20260230',
      'DTSTART;TZID=Bad/Zone:20260710T090000',
      'DTSTART;TZID=America/New_York:20260308T023000',
    ]) {
      expect(parseCalendar(source(date)).skipped).toBe(1)
    }
    expect(parseCalendar(source('DTSTART:20260401', 'RRULE:FREQ=DAILY')).skipped).toBe(1)
    expect(parseCalendar(source('DTSTART;VALUE=DATE:20260401')).events[0]?.time).toBe('00:00')
  })
  it('folds UTF-8 lines, escapes text and preserves identity on re-import', () => {
    const title = '计划会'.repeat(32) + '; \\ ,'
    const input = {
      id: 1,
      day: '2028-03-01',
      time: '13:45',
      title,
      kind: '日程',
      task: null,
      uid: 'a;b',
    }
    const text = exportCalendar([input], 'test')
    for (const line of text.split('\r\n'))
      expect(new TextEncoder().encode(line).length).toBeLessThanOrEqual(75)
    expect(parseCalendar(text).events).toEqual([
      { title, uid: 'a;b', day: input.day, time: input.time },
    ])
  })
})
describe('library', () => {
  it('shows source as text and rejects unknown or binary attachments', async () => {
    const html = '<img src="https://example.invalid">'
    expect(previewText('sample.html', html)).toBe(html)
    expect(previewText('data.json', '{"a":1}')).toContain('\n')
    expect((await readAttachment(new File([html], 'a.html'))).body).toEqual(html)
    for (const file of [
      new File(['bad'], 'x.exe'),
      new File(['\0'], 'x.txt'),
      new File(['x'], 'x.svg'),
    ])
      await expect(readAttachment(file)).rejects.toThrow()
  })
  it('preserves both versions including blank lines and repeated lines', () => {
    for (const [a, b] of [
      ['a\nb\na', 'a\nx\nb\na'],
      ['x\n', '\nx'],
      ['a\n'.repeat(2000), 'b\n'.repeat(2000)],
    ] as const) {
      const rows = compareLines(a, b)
      expect(
        rows
          .filter((r) => r.kind !== 'added')
          .map((r) => r.text)
          .join('\n'),
      ).toEqual(a)
      expect(
        rows
          .filter((r) => r.kind !== 'removed')
          .map((r) => r.text)
          .join('\n'),
      ).toEqual(b)
    }
  })
})

it('a duplicate does not reserve its other key when planning a mixed file', () => {
  const old = { uid: 'a', day: '2028-12-01', time: '10:00', title: 'A' }
  const first = { ...old, uid: 'b', day: '2029-03-02' }
  const later = { ...old, uid: 'c', day: '2029-01-01' }
  const source = [
    old,
    { ...old, uid: 'b' },
    first,
    { ...first, title: 'Other' },
    { ...first, uid: 'c' },
    later,
  ]
  const stored = [{ ...old, id: 1, kind: '日程', task: null }]
  const result = planImport(stored, source)
  expect(result.additions).toEqual([first, later])
  expect(result.duplicates).toHaveLength(4)
  expect(
    planImport(
      [...stored, ...[first, later].map((e, i) => ({ ...e, id: i + 2, kind: '日程', task: null }))],
      source,
    ).additions,
  ).toHaveLength(0)
})
