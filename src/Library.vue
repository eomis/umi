<script setup lang="ts">
import { tr, locale, weekday, shortDay, label } from './i18n'
import { ref, computed } from 'vue'
import {
  ChevronLeft,
  ChevronRight,
  Plus,
  Link2,
  ChevronDown,
  FileText,
  AppWindow,
  FileSpreadsheet,
} from '@lucide/vue'
import { dayKey, formatTime, type CalendarEntry, type Material } from './domain'
import { workspace } from './workspace'
import CalendarFiles from './CalendarFiles.vue'
import Dialog from './ui/Dialog.vue'
import SpaceLabel from './ui/SpaceLabel.vue'
defineProps<{ page: 'agenda' | 'files' }>()
const emit = defineEmits<{
  edit: [kind: 'date' | 'document', item?: CalendarEntry | Material]
  open: [id: number]
}>()
const { data } = workspace()
const date = ref(new Date()),
  scope = ref(0),
  filter = ref('全部'),
  choose = ref(false)
const mode = ref<'month' | 'week'>('month')
const key = dayKey
function shift(d: Date, n: number) {
  return new Date(d.getFullYear(), d.getMonth(), d.getDate() + n, 12)
}
const monday = (d: Date) => shift(d, -((d.getDay() + 6) % 7))
const days = computed(() => {
  const d = date.value
  const month = mode.value === 'month'
  const first = monday(month ? new Date(d.getFullYear(), d.getMonth(), 1) : d)
  const last = new Date(d.getFullYear(), d.getMonth() + 1, 0)
  const count = month ? (key(shift(first, 34)) < key(last) ? 42 : 35) : 7
  return Array.from({ length: count }, (_, i) => shift(first, i))
})
function move(n: number) {
  const d = date.value
  if (mode.value === 'week') {
    date.value = shift(d, n * 7)
    return
  }
  const last = new Date(d.getFullYear(), d.getMonth() + n + 1, 0)
  date.value = new Date(
    last.getFullYear(),
    last.getMonth(),
    Math.min(d.getDate(), last.getDate()),
    12,
  )
}
const dates = computed(() => {
  const map = new Map<string, CalendarEntry[]>()
  for (const e of [...data.value.dates].sort(
    (a, b) => a.time.localeCompare(b.time) || a.id - b.id,
  )) {
    const row = map.get(e.day) ?? []
    row.push(e)
    map.set(e.day, row)
  }
  return map
})
const events = (d: Date) => dates.value.get(key(d)) ?? []
const dayName = shortDay
const caption = computed(() =>
  mode.value === 'month'
    ? date.value.toLocaleDateString(locale.value, { month: 'long', year: 'numeric' })
    : dayName(days.value[0]!) + ' – ' + dayName(days.value[6]!),
)
const future = computed(() =>
  [...dates.value.keys()]
    .filter((d) => d > key(date.value))
    .sort()
    .slice(0, 3),
)
function add(d: Date) {
  date.value = d
  emit('edit', 'date', { id: 0, day: key(d), time: '14:00', kind: '日程', task: null, title: '' })
}
const task = (id: number | null) => data.value.tasks.find((t) => t.id === id)
const docs = computed(() =>
  data.value.docs.filter(
    (d) =>
      (filter.value === '全部' || d.kind === filter.value) &&
      (!scope.value || task(d.task)?.space === scope.value),
  ),
)
const types = computed(() => ['全部', ...new Set(data.value.docs.map((d) => d.kind))])
</script>
<template>
  <section v-if="page === 'agenda'" class="planner">
    <header class="line">
      <h2>{{ caption }}</h2>
      <button
        class="icon"
        :aria-label="mode === 'month' ? tr('previousMonth') : tr('previousWeek')"
        @click="move(-1)"
      >
        <ChevronLeft :size="17" />
      </button>
      <button
        class="icon"
        :aria-label="mode === 'month' ? tr('nextMonth') : tr('nextWeek')"
        @click="move(1)"
      >
        <ChevronRight :size="17" />
      </button>
      <button class="btn" @click="date = new Date()">{{ tr('today') }}</button>
      <span class="grow" />
      <CalendarFiles @select="date = new Date($event + 'T12:00')" />
      <div class="cal-switch">
        <button :aria-pressed="mode === 'month'" @click="mode = 'month'">
          {{ tr('month') }}</button><button :aria-pressed="mode === 'week'" @click="mode = 'week'">
          {{ tr('week') }}
        </button>
      </div>
      <button class="primary" @click="add(date)"><Plus :size="15" />{{ tr('newEvent') }}</button>
    </header>
    <div class="cal-body">
      <div
        class="cal-grid"
        :class="{ weekly: mode === 'week' }"
        :style="{ '--rows': days.length / 7 }"
      >
        <span v-for="day in days.slice(0, 7)" :key="day.getDay()">{{ weekday(day) }}</span>
        <div
          v-for="d in days"
          :key="key(d)"
          class="cal-day"
          :class="{
            dim: mode === 'month' && d.getMonth() !== date.getMonth(),
            today: key(d) === key(new Date()),
            picked: key(d) === key(date),
          }"
          @click="date = d"
          @dblclick.self="add(d)"
        >
          <button
            class="day-number"
            :aria-label="key(d)"
            :aria-pressed="key(d) === key(date)"
            @keydown.enter.shift.prevent="add(d)"
          >
            {{ d.getDate() }}
          </button>
          <button
            class="day-add"
            :aria-label="tr('addEventOn') + key(d) + tr('separatorAltAlt')"
            @click.stop="add(d)"
          >
            <Plus :size="14" />
          </button>
          <button
            v-for="e in events(d).slice(0, mode === 'week' ? undefined : 2)"
            :key="e.id"
            class="cal-chip"
            :data-kind="e.kind"
            :title="e.time + ' ' + e.title"
            @click.stop="
              () => {
                date = d
                emit('edit', 'date', e)
              }
            "
          >
            <time>{{ e.time }}</time><span class="ell">{{ e.title }}</span>
          </button>
          <button v-if="mode === 'month' && events(d).length > 2" class="extra" @click="date = d">
            +{{ events(d).length - 2 }}
          </button>
        </div>
      </div>
      <aside class="cal-list">
        <h3>
          {{ dayName(date) }} <small>{{ weekday(date) }}</small>
        </h3>
        <section v-for="e in events(date)" :key="e.id" class="event" :data-kind="e.kind">
          <button @click="emit('edit', 'date', e)">
            <time>{{ e.time }}</time><small>{{ label(e.kind) }}</small
            ><strong>{{ e.title }}</strong>
          </button>
          <button v-if="e.task" class="ghost" @click="emit('open', e.task)">
            <Link2 :size="13" /><span class="ell">{{ task(e.task)?.title }}</span>
          </button>
        </section>
        <button v-if="!events(date).length" class="cal-empty" @click="add(date)">
          <Plus :size="14" />{{ tr('addEvent') }}
        </button>
        <template v-if="future.length">
          <h4>{{ tr('comingUp') }}</h4>
          <button
            class="cal-next"
            v-for="day in future"
            :key="day"
            @click="date = new Date(day + 'T12:00')"
          >
            <time>{{ dayName(new Date(day + 'T12:00')) }}</time><span class="ell">{{
              dates.get(day)?.[0]?.title
            }}</span
            ><ChevronRight :size="13" />
          </button>
        </template>
      </aside>
    </div>
  </section>
  <section v-else class="page file-view">
    <div class="line bar">
      <button class="ghost" @click="choose = true">
        <SpaceLabel v-if="scope" :id="scope" /><template v-else>{{ tr('allSpaces') }}</template
        ><ChevronDown :size="14" /></button
      ><span class="grow" /><button class="primary" @click="$emit('edit', 'document')">
        <Plus :size="16" />{{ tr('addFile') }}
      </button>
    </div>
    <div class="tabs">
      <button v-for="k in types" :key="k" :class="{ selected: filter === k }" @click="filter = k">
        {{ label(k) }}
      </button>
    </div>
    <button v-for="d in docs" :key="d.id" class="entry" @click="$emit('edit', 'document', d)">
      <span class="thumb" :class="'t' + d.kind"
        ><component
          :is="d.kind === '网页' ? AppWindow : d.kind === '表格' ? FileSpreadsheet : FileText"
          class="i"
      /></span>
      <span class="grow"
        ><b>{{ d.title }}</b
        ><small>{{ label(d.kind) }} · {{ task(d.task)?.title || tr('personalFiles') }}</small></span
      ><SpaceLabel v-if="task(d.task)?.space" :id="task(d.task)!.space" /><time>{{
        formatTime(d.created).split(' ')[0]
      }}</time
      ><ChevronRight :size="16" />
    </button>
    <div v-if="!docs.length" class="empty">{{ tr('noFilesYet') }}</div>
    <Dialog v-if="choose" :title="tr('filterSpaces')" @close="choose = false"
      ><div class="dbody">
        <button
          class="row"
          @click="
            () => {
              scope = 0
              choose = false
            }
          "
        >
          {{ tr('allSpaces') }}</button><button
          class="row"
          v-for="s in data.spaces"
          :key="s.id"
          @click="
            () => {
              scope = s.id
              choose = false
            }
          "
        >
          <SpaceLabel :id="s.id" />
        </button></div
    ></Dialog>
  </section>
</template>
<style scoped>
.planner {
  display: flex;
  flex-direction: column;
  padding: 10px clamp(20px, 2.4vw, 44px) 26px;
  height: 100%;
  min-height: 510px;
  max-width: 1900px;
  margin: auto;
}
.planner header {
  gap: 6px;
  margin-bottom: 20px;
}
.planner h2 {
  font-size: 21px;
  letter-spacing: -0.6px;
  margin: 0 12px 0 0;
}
.cal-switch {
  background: var(--soft);
  padding: 3px;
  display: flex;
  border-radius: 12px;
  margin-right: 8px;
}
.cal-switch button {
  border-radius: 9px;
  padding: 5px 18px;
  color: var(--muted);
  font-size: 13px;
}
.cal-switch button[aria-pressed='true'] {
  color: var(--ink);
  background: white;
  box-shadow: 0 1px 4px var(--shadow);
}
.cal-body {
  display: grid;
  grid-template-columns: minmax(0, 1fr) clamp(198px, 21%, 310px);
  gap: clamp(18px, 2vw, 32px);
  flex: 1;
  min-height: 0;
}
.cal-grid {
  --rows: 5;
  display: grid;
  grid-template-columns: repeat(7, minmax(0, 1fr));
  grid-template-rows: 34px repeat(var(--rows), minmax(0, 1fr));
  gap: 1px;
  border-radius: 16px;
  border: 1px solid var(--line);
  background: var(--line);
  overflow: hidden;
}
.cal-grid > span {
  display: grid;
  place-content: center;
  background: var(--canvas);
  font-size: 12px;
  color: var(--muted);
}
.cal-day {
  position: relative;
  background: white;
  cursor: pointer;
  padding: 6px;
  overflow: hidden;
}
.cal-day.dim {
  background: var(--canvas);
  color: var(--icon-muted);
}
.cal-day:hover {
  background: var(--soft);
}
.cal-day.picked {
  background: var(--bubble);
  border-radius: 0;
}
.day-number,
.day-add {
  display: inline-grid;
  place-items: center;
  border-radius: 50%;
  height: 25px;
  width: 25px;
  line-height: 1;
  font-size: 13px;
  font-weight: 550;
}
.today .day-number {
  background: var(--signal);
  color: var(--ink);
}
.picked .day-number {
  background: var(--ink);
  color: var(--sheet);
}
.picked.today .day-number {
  position: relative;
}
.picked.today .day-number:after {
  content: '';
  position: absolute;
  right: -8px;
  width: 5px;
  height: 5px;
  border-radius: 50%;
  background: var(--signal);
}
.day-add {
  position: absolute;
  right: 4px;
  top: 5px;
  opacity: 0;
  color: var(--muted);
}
.cal-day:is(:hover, :focus-within) .day-add {
  opacity: 1;
}
.day-add:hover {
  background: var(--tint);
}
.cal-chip,
.cal-next,
.cal-empty {
  display: flex;
  align-items: center;
  gap: 5px;
  width: 100%;
  text-align: left;
}
.cal-chip {
  font-size: 12px;
  margin-top: 4px;
  line-height: 20px;
  padding: 0 5px;
  background: var(--soft);
  border-radius: 5px;
}
.cal-chip[data-kind='截止'],
.event[data-kind='截止'] time {
  background: #fff0e4;
  color: #914615;
}
.cal-chip time,
.cal-next time,
.event time {
  font-variant-numeric: tabular-nums;
  flex: none;
  font-size: 11px;
}
.cal-chip:hover,
.cal-next:hover,
.cal-empty:hover {
  background: var(--tint);
}
.extra {
  position: absolute;
  right: 6px;
  top: 8px;
  font-size: 11px;
  color: var(--muted);
}
.cal-day:hover .extra {
  display: none;
}
.weekly .cal-day,
.cal-list {
  overflow: auto;
}
.weekly .cal-chip {
  display: block;
  padding: 8px 6px;
  margin-top: 10px;
  overflow-wrap: anywhere;
}
.weekly .cal-chip span {
  display: block;
  white-space: normal;
}
.cal-list h3 {
  font-size: 17px;
  margin: 5px 0 14px;
}
.cal-list small {
  font-size: 12px;
  font-weight: 400;
  color: var(--muted);
  margin-left: 6px;
}
.cal-list .event {
  display: block;
  border: 0;
  border-bottom: 1px solid var(--line);
  padding: 4px 0;
  margin: 0;
}
.cal-list .event > button:first-child {
  padding: 8px;
  border-radius: 10px;
  display: block;
  width: 100%;
  text-align: left;
}
.event time {
  font-size: 13px;
  font-weight: 550;
  border-radius: 5px;
}
.event strong {
  display: block;
  margin-top: 6px;
  font-size: 14px;
  overflow-wrap: anywhere;
}
.event .ghost {
  max-width: 100%;
  margin-top: 5px;
  font-size: 12px;
  padding: 0;
}
.cal-empty {
  justify-content: center;
  padding: 14px;
  border: 1px dashed var(--control-line);
  border-radius: 12px;
  color: var(--muted);
  font-size: 13px;
}
.cal-list h4 {
  margin: 28px 0 8px;
  font-size: 12px;
  color: var(--muted);
}
.cal-next {
  padding: 9px 4px;
  border-radius: 8px;
  font-size: 13px;
  gap: 9px;
}
.cal-next time {
  color: var(--muted);
}
.cal-next svg {
  margin-left: auto;
  flex: none;
}
@media (max-width: 1150px) {
  .cal-chip time {
    display: none;
  }
  .weekly .cal-chip time {
    display: block;
  }
  .cal-day {
    padding: 4px;
  }
}
@media (max-height: 755px) {
  .cal-day {
    padding: 3px;
  }
  .cal-chip {
    margin-top: 2px;
    font-size: 11px;
    line-height: 17px;
  }
  .day-number {
    height: 21px;
    width: 21px;
  }
  .day-add {
    top: 1px;
  }
}
</style>
