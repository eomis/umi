import { computed, ref, onUnmounted, type Ref } from 'vue'
import { saved } from '../prefs'

export const railMin = 196,
  viewerMin = 300,
  chatMin = 420
export const railDefault = 228
// Two 7px margins. Flex minima also protect the frame before window.resize fires.
const gutters = 14
export function sizes(
  viewport: number,
  preferredRail: number,
  preferredViewer: number,
  reading: boolean,
) {
  const budget = viewport - chatMin - gutters
  const railMax = Math.max(railMin, Math.min(384, reading ? budget - viewerMin : viewport - 680))
  const rail = Math.min(railMax, Math.max(railMin, preferredRail))
  const defaultViewer = Math.max(viewerMin, Math.round(viewport * 0.34))
  const viewerMax = Math.max(viewerMin, Math.min(720, budget - rail))
  const viewer = Math.min(viewerMax, Math.max(viewerMin, preferredViewer || defaultViewer))
  return {
    rail,
    viewer,
    viewerMax,
    railMax: reading ? Math.min(railMax, Math.max(railMin, budget - viewer)) : railMax,
  }
}
export function usePanes(reading: Ref<boolean>) {
  const viewport = ref(window.innerWidth)
  const preferredRail = saved('sidebarWidth', railDefault)
  const preferredViewer = saved('viewerWidth', 0)
  const measure = () => {
    viewport.value = window.innerWidth
  }
  window.addEventListener('resize', measure)
  onUnmounted(() => window.removeEventListener('resize', measure))
  const widths = computed(() =>
    sizes(viewport.value, preferredRail.value, preferredViewer.value, reading.value),
  )
  return { widths, preferredRail, preferredViewer }
}
