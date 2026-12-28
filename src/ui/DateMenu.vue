<script setup lang="ts">
import { computed, nextTick, ref } from 'vue'
import { ChevronLeft, ChevronRight } from '@lucide/vue'
import { dayKey } from '../domain'
import { locale, tr } from '../i18n'

const props = defineProps<{ field: HTMLInputElement }>()
const emit = defineEmits<{ choose: [value: string] }>()
const clockOnly = props.field.type === 'time'
const dayOnly = props.field.type === 'date'
const now = new Date()
const original = props.field.value.split('T')
const selected = ref(!clockOnly && original[0] ? original[0] : dayKey(now))
const cursor = ref(new Date(selected.value + 'T12:00'))
const digits = (n: number) => String(n).padStart(2, '0')
const clock = (d: Date) => digits(d.getHours()) + ':' + digits(d.getMinutes())
const time = ref(original.at(-1)?.includes(':') ? original.at(-1)!.slice(0, 5) : clock(now))
const validTime = computed(() => /^([01]\d|2[0-3]):[0-5]\d$/.test(time.value))
const month = computed(() =>
  cursor.value.toLocaleDateString(locale.value, { month: 'long', year: 'numeric' }),
)
const names = computed(() =>
  Array.from({ length: 7 }, (_, n) =>
    new Date(2024, 0, 1 + n).toLocaleDateString(locale.value, { weekday: 'short' }),
  ),
)
const days = computed(() => {
  const date = new Date(cursor.value)
  date.setDate(1)
  date.setDate(1 - ((date.getDay() + 6) % 7))
  return Array.from({ length: 42 }, () => {
    const d = new Date(date)
    date.setDate(date.getDate() + 1)
    return d
  })
})
const grid = ref<HTMLElement>()
function shift(months: number) {
  const d = new Date(cursor.value)
  d.setDate(1)
  d.setMonth(d.getMonth() + months)
  cursor.value = d
}
function arrow(e: KeyboardEvent) {
  const delta = (
    { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -7, ArrowDown: 7 } as Record<string, number>
  )[e.key]
  if (!delta) return
  e.preventDefault()
  const d = new Date(cursor.value)
  d.setDate(d.getDate() + delta)
  cursor.value = d
  void nextTick(() => grid.value?.querySelector<HTMLButtonElement>('button[tabindex="0"]')?.focus())
}
function pick(d: Date) {
  selected.value = dayKey(d)
  cursor.value = d
  if (dayOnly) emit('choose', selected.value)
}
function commit() {
  if (validTime.value) emit('choose', clockOnly ? time.value : selected.value + 'T' + time.value)
}
</script>
<template>
  <div class="picker">
    <template v-if="!clockOnly">
      <div class="month">
        <button type="button" :aria-label="tr('previousMonth')" @click="shift(-1)">
          <ChevronLeft :size="15" />
        </button>
        <strong aria-live="polite">{{ month }}</strong>
        <button type="button" :aria-label="tr('nextMonth')" @click="shift(1)">
          <ChevronRight :size="15" />
        </button>
      </div>
      <div class="days" ref="grid" @keydown="arrow">
        <small v-for="n in names" :key="n">{{ n }}</small>
        <button
          v-for="day in days"
          :key="dayKey(day)"
          type="button"
          :tabindex="dayKey(day) === dayKey(cursor) ? 0 : -1"
          :aria-label="dayKey(day)"
          :class="{ dim: day.getMonth() !== cursor.getMonth() }"
          :aria-pressed="dayKey(day) === selected"
          @click="pick(day)"
        >
          {{ day.getDate() }}
        </button>
      </div>
    </template>
    <div v-if="!dayOnly" class="clock">
      <input
        type="text"
        :aria-label="tr('time')"
        maxlength="5"
        placeholder="HH:mm"
        autocomplete="off"
        v-model="time"
        @keydown.enter.prevent="commit"
      />
      <button type="button" @click="time = clock(new Date())">{{ tr('now') }}</button>
      <button type="button" class="accept" :disabled="!validTime" @click="commit">
        {{ tr('done') }}
      </button>
    </div>
    <div class="quick" v-if="!clockOnly">
      <button type="button" @click="pick(new Date())">{{ tr('today') }}</button>
      <button v-if="!field.required" type="button" @click="emit('choose', '')">
        {{ tr('clearField') }}
      </button>
    </div>
  </div>
</template>
<style scoped>
.picker {
  padding: 4px;
  font-size: 13px;
  font-variant-numeric: tabular-nums;
}
.month,
.clock,
.quick {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 6px;
}
.picker button {
  height: 30px;
  min-width: 30px;
  border-radius: 8px;
  padding: 0 6px;
  font-size: 13px;
  color: var(--ink);
  background: none;
}
.picker button:hover {
  background: var(--soft);
}
.days {
  display: grid;
  grid-template-columns: repeat(7, 1fr);
  gap: 2px;
  margin: 7px 0;
}
.days .dim,
.days small {
  color: var(--muted);
}
.days small {
  text-align: center;
  line-height: 24px;
}
.days button[aria-pressed='true'],
.picker button.accept {
  background: var(--fill);
  color: var(--on-fill);
}
.quick {
  padding-top: 5px;
  border-top: 1px solid var(--line);
}
.clock {
  padding: 4px 0;
}
.clock input {
  width: 74px;
  padding: 4px 8px;
  margin: 0;
  line-height: 20px;
  text-align: center;
  font-variant-numeric: tabular-nums;
  border-radius: 8px;
}
.clock + .quick {
  margin-top: 4px;
}
</style>
