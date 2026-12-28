<script setup lang="ts">
import { computed, ref } from 'vue'
import { CalendarSync } from '@lucide/vue'
import { workspace } from './workspace'
import { tr } from './i18n'
import { desktop } from './native'
import { example, saved } from './prefs'
import { exportCalendar, parseCalendar, planImport } from './calendar'
import CalendarPreview from './ui/CalendarPreview.vue'
import Dialog from './ui/Dialog.vue'
import FilePicker from './ui/FilePicker.vue'
const { change, writing, error, data } = workspace()
const emit = defineEmits<{ select: [day: string] }>()
const show = ref(false),
  pending = ref<ReturnType<typeof parseCalendar>>(),
  filename = ref(''),
  message = ref(''),
  busy = ref(false)
const preview = computed(() => pending.value && planImport(data.value.dates, pending.value.events))
const namespace = saved('calendarUID', '')
const zone = Intl.DateTimeFormat().resolvedOptions().timeZone
function close() {
  if (busy.value) return
  show.value = false
  pending.value = undefined
  filename.value = ''
  message.value = ''
}
async function inspect(file: File) {
  busy.value = true
  filename.value = file.name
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
  if (!pending.value || !preview.value?.additions.length) return
  busy.value = true
  const { events, skipped } = pending.value
  // Recheck the original sequence under the write lock, including duplicates.
  const result = await change({ kind: 'importCalendar', events })
  busy.value = false
  if (result === undefined) {
    message.value = error.value
    return
  }
  message.value =
    tr('addedCount') +
    ' ' +
    result.count +
    ' · ' +
    tr('existingCount') +
    ' ' +
    (events.length - result.count) +
    ' · ' +
    tr('skippedEvents') +
    ' ' +
    skipped
  if (result.first) emit('select', result.first)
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
      a.download = 'umi.ics'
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
      <small class="calendar-note">{{ zone }} · {{ tr('calendarHelp') }}</small>
      <FilePicker
        :caption="tr('readCalendar')"
        accept=".ics,text/calendar"
        :disabled="busy || writing"
        :filename="filename"
        @pick="inspect"
      />
      <div role="status" aria-atomic="true">
        <p v-if="pending && preview" class="counts">
          <span>{{ tr('validEvents') }} {{ preview.additions.length }}</span>
          <span>{{ tr('existingCount') }} {{ preview.duplicates.length }}</span>
          <span>{{ tr('skippedEvents') }} {{ pending.skipped }}</span>
        </p>
        <p v-if="message">{{ message }}</p>
      </div>
      <template v-if="preview">
        <section v-for="(events, key) in preview" :key="key" :class="key">
          <template v-if="events.length">
            <h4 v-if="preview.additions.length && preview.duplicates.length">
              {{ key === 'additions' ? tr('validEvents') : tr('existingCount') }}
            </h4>
            <CalendarPreview :events="events" />
          </template>
        </section>
      </template>
    </div>
    <footer class="dfoot">
      <button class="btn" :disabled="busy || !data.dates.length" @click="download">
        {{ tr('exportDates') }}</button><span class="grow" /><button
        class="primary"
        :disabled="writing || busy || !preview?.additions.length"
        @click="save"
      >
        {{ tr('importDates') }}
      </button>
    </footer>
  </Dialog>
</template>
<style scoped>
.calendar-note {
  display: block;
  margin-bottom: 12px;
  line-height: 1.55;
}
.counts {
  display: flex;
  gap: 16px;
  flex-wrap: wrap;
}
.counts span:first-child {
  color: var(--ink);
  font-weight: 600;
}
h4 {
  margin: 16px 0 6px;
  font-size: 13px;
}
</style>
