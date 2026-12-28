<script setup lang="ts">
import UpdateSettings from './UpdateSettings.vue'
import { useId } from 'vue'
import { Bell, Keyboard, Monitor } from '@lucide/vue'
import { tr } from './i18n'
import type { DesktopControls } from './useDesktop'

defineProps<{ controls: DesktopControls }>()
const prefix = useId()
const keys = /Mac/.test(navigator.platform) ? '⌘ Shift U' : 'Ctrl Shift U'
const rows = [
  ['tray', Monitor, 'desktopTray', 'desktopTrayHint', 'desktopTrayFailed'],
  [
    'notifications',
    Bell,
    'desktopNotifications',
    'desktopNotificationsHint',
    'desktopNotificationsFailed',
  ],
  ['shortcut', Keyboard, 'desktopShortcut', 'desktopShortcutHint', 'desktopShortcutFailed'],
] as const
</script>
<template>
  <section class="page prefs">
    <header class="pref-title line">
      <h2>{{ tr('general') }}</h2>
    </header>
    <h3 class="pref-section">{{ tr('desktopAndReminders') }}</h3>
    <div class="pref-group">
      <div v-for="[id, icon, label, hint, failure] in rows" :key="id" class="setting line">
        <span class="pref-icon"><component :is="icon" :size="18" aria-hidden="true" /></span>
        <div class="grow">
          <b>{{ tr(label) }}</b>
          <small :id="prefix + id"
            ><kbd v-if="id === 'shortcut'">{{ keys }}</kbd> {{ tr(hint) }}</small
          >
          <small v-if="controls.failed[id]" class="danger" role="alert">{{ tr(failure) }}</small>
        </div>
        <button
          role="switch"
          class="switch"
          :class="{ on: controls.enabled[id] }"
          :aria-label="tr(label)"
          :aria-describedby="prefix + id"
          :aria-checked="controls.enabled[id]"
          :disabled="!controls.available || controls.busy"
          @click="controls.toggle(id)"
        >
          <i />
        </button>
      </div>
    </div>
    <p v-if="!controls.available" class="pref-note">{{ tr('desktopUnavailable') }}</p>
    <UpdateSettings />
  </section>
</template>
