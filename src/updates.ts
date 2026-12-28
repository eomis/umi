import { computed, ref } from 'vue'
import { desktop, type Update } from './native'
import { example, saved } from './prefs'

// Keep in-flight requests alive when navigating away from Settings.
export const autoCheck = saved('checkUpdatesOnLaunch', false)
export const available = ref<Update>()
export const savedPath = ref('')
export const busy = ref<'checking' | 'downloading'>()
export const current = ref(false)
export const hasUpdate = computed(() => Boolean(available.value && !savedPath.value))
const errors = [
  'updateNetwork',
  'updateInvalid',
  'updateStorage',
  'updateExists',
  'updateUnsupported',
] as const
export const failure = ref<(typeof errors)[number]>()

export async function checkUpdates(onLaunch = false) {
  if (example || busy.value || (onLaunch && !autoCheck.value)) return
  busy.value = 'checking'
  current.value = false
  available.value = undefined
  failure.value = undefined
  savedPath.value = ''
  try {
    available.value = (await desktop.checkUpdate()) ?? undefined
    current.value = !available.value
  } catch (error) {
    failure.value = errors.find((e) => e === error) ?? 'updateNetwork'
  } finally {
    busy.value = undefined
  }
}

export async function downloadUpdate() {
  if (example || busy.value || !available.value || savedPath.value) return
  busy.value = 'downloading'
  failure.value = undefined
  try {
    savedPath.value = await desktop.downloadUpdate(available.value)
  } catch (error) {
    failure.value = errors.find((e) => e === error) ?? 'updateNetwork'
    if (failure.value === 'updateInvalid') available.value = undefined
  } finally {
    busy.value = undefined
  }
}
