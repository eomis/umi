import { computed, ref } from 'vue'

export type PreviewTarget =
  | { kind: 'task'; id: number }
  | { kind: 'document'; id: number }
  | { kind: 'web'; url: string }
  | { kind: 'snapshot'; id: number; title: string; body: string; markdown?: boolean }

export function pageUrl(raw: string) {
  if (raw.length > 4096 || !/^https:\/\//i.test(raw) || /\s|\\/.test(raw)) return
  try {
    const u = new URL(raw)
    if (
      u.username ||
      u.password ||
      u.port ||
      u.hostname.endsWith('.') ||
      !/^[a-z0-9.-]+\.[a-z]{2,}$/i.test(u.hostname) ||
      /\.(localhost|local|internal|lan)$/.test(u.hostname)
    )
      return
    return u.href
  } catch {
    return
  }
}

function identity(item: PreviewTarget) {
  return item.kind === 'web' ? item.url : item.kind + ':' + item.id
}
export function useViewer() {
  const history = ref<PreviewTarget[]>([])
  const index = ref(-1)
  const current = computed(() => history.value[index.value])
  const canBack = computed(() => index.value > 0)
  const canForward = computed(() => index.value < history.value.length - 1)
  function visit(target: PreviewTarget) {
    if (target.kind === 'web' && !pageUrl(target.url)) return
    const item = current.value
    if (item && identity(item) === identity(target)) return
    history.value = [...history.value.slice(0, index.value + 1), target].slice(-25)
    index.value = history.value.length - 1
  }
  function move(step: 1 | -1) {
    if (history.value[index.value + step]) index.value += step
  }
  function close() {
    history.value = []
    index.value = -1
  }
  return { current, canBack, canForward, visit, move, close }
}
