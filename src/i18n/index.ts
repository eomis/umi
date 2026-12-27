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
  const overview =
    /^(目前没有等你处理的事项。|有 (\d+) 件事等你处理。)(?:另有 (\d+) 件正在进行。)?$/.exec(text)
  if (overview) {
    const count = Number(overview[2] ?? 0)
    return (
      (count === 0
        ? 'No tasks need your attention.'
        : count === 1
          ? 'One task needs your attention.'
          : count + ' tasks need your attention.') +
      (overview[3] ? ' In progress: ' + overview[3] + '.' : '')
    )
  }
  const receipt = /^已新建「(.+)」。$/.exec(text)
  if (receipt) return 'Created “' + receipt[1] + '”.'
  return label(text)
}
