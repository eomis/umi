import type { Worker, Provider } from './domain'
import { ref, watch } from 'vue'
export const example = new URLSearchParams(location.search).has('example')
// A copied WebView profile may still contain v0.6 settings. Never overwrite
// newer keys or drop drafts when storage is full. Example mode stays isolated.
if (!example) {
  try {
    const legacyPrefix = 'molly.'
    for (const key of Object.keys(localStorage).filter((k) => k.startsWith(legacyPrefix))) {
      const replacement = 'umi.' + key.slice(legacyPrefix.length)
      const raw = localStorage.getItem(key)
      if (raw === null) continue
      if (localStorage.getItem(replacement) === null) localStorage.setItem(replacement, raw)
      localStorage.removeItem(key)
    }
  } catch {
    /* blocked storage or exhausted quota, retry on next launch */
  }
}
// Preserve a reviewed attachment across in-app navigation, never in localStorage.
export const projectDraft = ref('')
const temporary = new Map<string, string>()
export function saved<T>(key: string, initial: T) {
  const state = ref<T>(initial)
  try {
    const raw = example ? temporary.get(key) : localStorage.getItem('umi.' + key)

    if (raw) {
      const value = key === 'chat' || key.startsWith('draft.') ? raw : JSON.parse(raw)
      if (
        value !== null &&
        typeof value === typeof initial &&
        Array.isArray(value) === Array.isArray(initial)
      )
        state.value = value
    }
  } catch {
    /* Preferences are optional. */
  }
  watch(
    state,
    (v) => {
      const serialized = key === 'chat' || key.startsWith('draft.') ? String(v) : JSON.stringify(v)
      if (example) {
        temporary.set(key, serialized)
        return
      }
      try {
        localStorage.setItem('umi.' + key, serialized)
      } catch {
        /* In-memory fallback. */
      }
    },
    { deep: true, flush: 'sync' },
  )
  return state
}
export const localFiles = saved('localFiles', !example)
export const profile = saved('name', example ? 'Alex' : '我')

export const sources = saved('sources', [] as Provider[])
export const workers = saved('agents', [] as Worker[])

export function showExample() {
  location.search = '?example'
}
export const avatar = saved('avatar', '')
