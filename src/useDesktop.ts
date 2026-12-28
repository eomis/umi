import { computed, onUnmounted, reactive, ref, watch, type Ref } from 'vue'
import { reminderPlan } from './attention'
import type { Workspace } from './domain'
import { locale } from './i18n'
import { desktop, type DesktopSignal } from './native'
import { example, saved } from './prefs'

export type Control = 'tray' | 'notifications' | 'shortcut'
export type Activation = Exclude<DesktopSignal, { kind: 'failed' }>
export interface DesktopControls {
  available: boolean
  busy: boolean
  enabled: Record<Control, boolean>
  failed: Partial<Record<Control, boolean>>
  toggle: (control: Control) => void
}

export function useDesktop(
  data: Ref<Workspace>,
  ready: Ref<boolean>,
  now: Ref<Date>,
  activate: (event: Activation) => void,
) {
  const preferences = {
    tray: saved('keepRunning', false),
    notifications: saved('notifications', false),
    shortcut: saved('quickInput', false),
  }
  const state = reactive<DesktopControls>({
    available: false,
    busy: false,
    enabled: { tray: false, notifications: false, shortcut: false },
    failed: {},
    toggle(control) {
      if (!state.available || state.busy) return
      state.busy = true
      void apply(control, !state.enabled[control], true).finally(() => (state.busy = false))
    },
  })
  const chinese = computed(() => locale.value === 'zh-CN')

  async function apply(control: Control, enabled: boolean, userAction = false) {
    try {
      if (control === 'tray') await desktop.tray(enabled, chinese.value)
      else if (control === 'shortcut') await desktop.shortcut(enabled)
      else await desktop.notifications(enabled, userAction && enabled)
      state.enabled[control] = enabled
      state.failed[control] = false
      if (userAction) preferences[control].value = enabled
    } catch {
      // A failed restore must not silently reactivate a switch that now reads off.
      if (enabled && !state.enabled[control]) preferences[control].value = false
      state.failed[control] = true
    }
  }

  function failed() {
    preferences.notifications.value = false
    state.enabled.notifications = false
    state.failed.notifications = true
  }

  // Use the existing clock to notice time zone changes. Never poll the native bridge.
  const offset = computed(() => now.value.getTimezoneOffset())
  const plan = computed(() => {
    if (!state.enabled.notifications || !ready.value) return
    return { offset: offset.value, chinese: chinese.value, dates: reminderPlan(data.value) }
  })
  watch(plan, (value, previous) => {
    if (!value || JSON.stringify(value) === JSON.stringify(previous)) return
    void desktop.schedule(value.dates, value.chinese).catch(failed)
  })
  watch(chinese, () => {
    if (state.enabled.tray) void apply('tray', true)
  })

  // Do not discard edits or submit an open sheet when a system action arrives.
  const pending = ref<Activation>()
  let observer: MutationObserver | undefined
  function resume() {
    if (!pending.value || !ready.value) return
    if (document.querySelector('dialog[open]:not(#desk)')) {
      observer ??= new MutationObserver(resume)
      observer.observe(document.body, { childList: true, subtree: true, attributeFilter: ['open'] })
      return
    }
    observer?.disconnect()
    const event = pending.value
    pending.value = undefined
    activate(event)
  }
  watch(ready, resume)
  onUnmounted(() => observer?.disconnect())

  async function initialize() {
    const bound = await desktop
      .bind((event) => {
        if (example) return
        if (event.kind === 'failed') return failed()
        pending.value = event
        resume()
      })
      .catch(() => false)
    if (!bound) return
    // The example is a WebView reload in the same process. Detach real controls.
    await apply('tray', !example && preferences.tray.value)
    await apply('shortcut', !example && preferences.shortcut.value)
    if (!example && preferences.notifications.value) await apply('notifications', true)
    state.available = !example
  }
  return { controls: state, initialized: initialize() }
}
