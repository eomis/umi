import { systemReply, tr } from './i18n'
import type { Message, Material } from './domain'
import type { PreviewTarget } from './viewer'

export type Reading = {
  summary: string
  file?: {
    title: string
    body: string
    target: Extract<PreviewTarget, { kind: 'snapshot' | 'document' }>
  }
}

// Preserve old turns and read-only results exactly. This projection never changes
// stored messages or creates library entries on load.
export function reading(m: Message, doc?: Material): Reading {
  const body = doc ? m.body.replace(/^(已将《[^\n]+》存入事项资料。)\n[\s\S]*$/, '$1') : m.body
  const text = m.run ? systemReply(body) : body
  if (doc)
    return {
      summary: text,
      file: { title: doc.title, body: doc.body, target: { kind: 'document', id: doc.id } },
    }
  if (m.run?.overview || m.undone || m.receipt || m.run?.date) return { summary: text }
  const heading = /^([\s\S]{1,420}?)\n\n# ([^\n]{1,180})\n\n([\s\S]+)$/.exec(text)
  if (heading) return snapshot(m, heading[1]!, heading[2]!, heading[3]!)
  const lines = text.split('\n')
  if (text.length <= 640 && lines.length <= 14) return { summary: text }
  const title =
    lines
      .find((line) => /^#{1,4} /.test(line))
      ?.replace(/^#+ /, '')
      .trim() || tr('fullReply')
  const first = lines[0]?.trim() || ''
  const lead = first.match(/^.{1,200}?(?:[。！？]|[.!?](?=\s|$))/u)?.[0]
  const summary = /^(?:[#>|*-]|\x60{3})/.test(first)
    ? ''
    : lead || (first.length <= 180 ? first : '')
  return snapshot(m, summary, title, text)
}

function snapshot(m: Message, summary: string, title: string, body: string): Reading {
  return {
    summary,
    file: { title, body, target: { kind: 'snapshot', id: m.id, title, body, markdown: true } },
  }
}
