import { computed, ref, watch } from 'vue'
import en from './en.json' with { type: 'json' }
import zh from './zh-CN.json' with { type: 'json' }

export type Language = 'system' | 'zh-CN' | 'en'
type Key = keyof typeof en
const storageKey = 'umi.language'
function preference(): Language {
  try {
    const saved = localStorage.getItem(storageKey)
    if (saved === 'en' || saved === 'zh-CN') return saved
  } catch {
    /* Storage may be unavailable in an isolated WebView. */
  }
  return 'system'
}
const systemLocale = () =>
  typeof window === 'undefined' || /^zh\b/i.test(navigator.language) ? 'zh-CN' : 'en'
const system = ref(systemLocale())
export const language = ref<Language>(preference())
export const locale = computed(() => (language.value === 'system' ? system.value : language.value))
if (typeof window !== 'undefined') {
  window.addEventListener('languagechange', () => (system.value = systemLocale()))
  watch(locale, (value) => (document.documentElement.lang = value), { immediate: true })
  watch(
    language,
    (value) => {
      if (new URLSearchParams(location.search).has('example')) return
      try {
        localStorage.setItem(storageKey, value)
      } catch {
        /* Session only. */
      }
    },
    { flush: 'sync' },
  )
}
export function tr(key: Key): string {
  return locale.value === 'zh-CN' ? zh[key] : en[key]
}
// Used only for built-in labels persisted by older versions. Never translate user content.
const keys = new Map((Object.keys(zh) as Key[]).map((k) => [zh[k], k]))
export function label(value: string): string {
  const key = keys.get(value)
  return key ? tr(key) : value
}
export const weekday = (date: Date) => date.toLocaleDateString(locale.value, { weekday: 'short' })
export const shortDay = (date: Date) =>
  date.toLocaleDateString(locale.value, { month: 'short', day: 'numeric' })

// Only format known system receipts. Original messages and model prose stay intact.
export function systemReply(text: string) {
  if (locale.value !== 'en') return text
  const [header = '', ...lines] = text.split('\n')
  if (header === '请确认事项编号。') return [tr('taskNumberPrompt'), ...lines].join('\n')
  const overview =
    /^(目前没有等你处理的事项。|有 (\d+) 件事等你处理。)(?:其中 (\d+) 件已逾期。)?(?:另有 (\d+) 件正在进行。)?$/.exec(
      header,
    )
  if (overview) {
    const count = Number(overview[2] ?? 0)
    return (
      (count === 0
        ? 'No tasks need your attention.'
        : count === 1
          ? 'One task needs your attention.'
          : count + ' tasks need your attention.') +
      (overview[3]
        ? overview[3] === '1'
          ? ' One is overdue.'
          : ' ' + overview[3] + ' are overdue.'
        : '') +
      (overview[4] ? ' In progress: ' + overview[4] + '.' : '') +
      (lines.length ? '\n' + lines.join('\n') : '')
    )
  }
  const delivered = /^已将《(.+)》存入事项资料。$/.exec(text)
  if (delivered) return 'Saved “' + delivered[1] + '” to the task.'
  const receipt = /^已新建「(.+)」。$/.exec(text)
  if (receipt) return 'Created “' + receipt[1] + '”.'
  return label(text)
}

// Only receipt-free local check-ins use this format. Leave user text and
// model responses intact, including the task and checklist names.
export function systemComment(c: { role: string; body: string; run?: unknown }) {
  if (locale.value !== 'en' || c.role !== 'assistant') return c.body
  if (c.run && /^已将《.+》存入事项资料。$/.test(c.body)) return systemReply(c.body)
  if (c.run)
    return c.body === zh.fileDraftSaved || c.body === zh.fileDraftClarify ? label(c.body) : c.body
  const [first = '', ...lines] = c.body.split('\n')
  const header = /^跟进「(.+)」 · (等待中|进行中|等我处理)$/.exec(first)
  if (!header) return c.body
  return [
    tr('followUp') + ' · ' + header[1] + ' · ' + label(header[2]!),
    ...lines.map((line) => {
      if (line.startsWith('下一步 · ')) return tr('nextStep') + line.slice(3)
      const steps = /^清单还有 (\d+) 项(?:，第一项是「(.+)」)?。$/.exec(line)
      if (steps)
        return (
          tr('remainingChecklist') +
          ' · ' +
          steps[1] +
          (steps[2] ? '\n' + tr('firstChecklistItem') + ' · ' + steps[2] : '')
        )
      const children = /^还有 (\d+) 件子事项未完成。$/.exec(line)
      return children ? tr('openChildren') + ' · ' + children[1] : label(line)
    }),
  ].join('\n')
}
