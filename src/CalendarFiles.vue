<script setup lang="ts">
import { ref } from 'vue'
import { CalendarSync } from '@lucide/vue'
import { workspace } from './workspace'
import { tr } from './i18n'
import { desktop } from './native'
import { example, saved } from './prefs'
import { exportCalendar, parseCalendar } from './calendar'
import Dialog from './ui/Dialog.vue'
const { change, writing, error, data } = workspace()
const emit = defineEmits<{ select: [day: string] }>()
const show = ref(false),
  pending = ref<ReturnType<typeof parseCalendar>>(),
  message = ref(''),
  busy = ref(false)
const namespace = saved('calendarUID', '')
const zone = Intl.DateTimeFormat().resolvedOptions().timeZone
function close() {
  if (busy.value) return
  show.value = false
  pending.value = undefined
  message.value = ''
}
async function inspect(e: Event) {
  const input = e.target as HTMLInputElement,
    file = input.files?.[0]
  input.value = ''
  if (!file) return
  busy.value = true
  message.value = ''
  pending.value = undefined
  try {
    if (file.size > 2000000) throw Error()
    pending.value = parseCalendar(
      new TextDecoder('utf-8', { fatal: true }).decode(await file.arrayBuffer()),
    )
  } catch {
    message.value = tr('badCalendar')
  } finally {
    busy.value = false
  }
}
async function save() {
  if (!pending.value?.events.length) return
  busy.value = true
  const events = pending.value.events
  const count = await change({ kind: 'importCalendar', events })
  busy.value = false
  if (count === undefined) {
    message.value = error.value
    return
  }
  message.value =
    tr('addedCount') + ' ' + count + ' · ' + tr('existingCount') + ' ' + (events.length - count)
  if (count) emit('select', events[0]!.day)
  pending.value = undefined
}
async function download() {
  busy.value = true
  try {
    if (!namespace.value) namespace.value = crypto.randomUUID()
    const text = exportCalendar(data.value.dates, namespace.value)
    if (example) {
      const a = document.createElement('a')
      a.href = URL.createObjectURL(new Blob([text], { type: 'text/calendar' }))
      a.download = 'UMI.ics'
      a.click()
      setTimeout(() => URL.revokeObjectURL(a.href), 30000)
      message.value = tr('exampleDownload')
    } else message.value = tr('calendarSaved') + ' ' + (await desktop.exportCalendar(text))
  } catch {
    message.value = tr('exportFailure')
  } finally {
    busy.value = false
  }
}
</script>
<template>
  <button
    class="icon"
    :aria-label="tr('calendarFiles')"
    :title="tr('calendarFiles')"
    @click="show = true"
  >
    <CalendarSync :size="17" />
  </button>
  <Dialog v-if="show" :title="tr('calendarFiles')" @close="close">
    <div class="dbody">
      <p>{{ tr('calendarHelp') }} · {{ zone }}</p>
      <label
        >{{ tr('readCalendar')
        }}<input
          type="file"
          accept=".ics,text/calendar"
          :disabled="busy || writing"
          @change="inspect"
      /></label>
      <template v-if="pending">
        <p>
          {{ tr('validEvents') }} {{ pending.events.length }} · {{ tr('skippedEvents') }}
          {{ pending.skipped }}
        </p>
        <div v-for="(event, i) in pending.events.slice(0, 5)" :key="i" class="row">
          <small>{{ event.day }} {{ event.time }}</small
          ><span class="ell">{{ event.title }}</span>
        </div>
      </template>
      <p role="status">{{ message }}</p>
    </div>
    <footer class="dfoot">
      <button class="btn" :disabled="busy || !data.dates.length" @click="download">
        {{ tr('exportDates') }}</button><span class="grow" /><button
        class="primary"
        :disabled="writing || busy || !pending?.events.length"
        @click="save"
      >
        {{ tr('importDates') }}
      </button>
    </footer>
  </Dialog>
</template>
