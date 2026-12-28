<script setup lang="ts">
import { tr } from './i18n'
import { ref, computed, onUnmounted } from 'vue'
import {
  CalendarClock,
  MessagesSquare,
  CornerDownRight,
  Search,
  ListChecks,
  SlidersHorizontal,
  Ellipsis,
  Columns3,
  Rows3,
  Layers2,
  ChevronDown,
  Pin,
  Plus,
  Pencil,
  Check,
} from '@lucide/vue'
import { workspace } from './workspace'
import {
  states,
  statuses,
  displayDay,
  dayKey,
  taskNumber,
  findTasks,
  type Status,
  type Task,
  type CalendarEntry,
} from './domain'
import Input from './ui/Input.vue'
import Button from './ui/Button.vue'
import Dialog from './ui/Dialog.vue'
import StatusMark from './ui/StatusMark.vue'
import SpaceLabel from './ui/SpaceLabel.vue'
import { saved } from './prefs'
const props = defineProps<{ unread: Set<number>; archived?: boolean }>()
const emit = defineEmits<{ create: [space: number | null, status?: Status]; open: [id: number] }>()
const { data, change, writing, error } = workspace()
const scope = saved('scope', 0),
  layout = saved('layout', 'board'),
  archived = computed(() => props.archived)
const current = computed(() => data.value.spaces.find((s) => s.id === scope.value))
const dialog = ref<'choose' | 'edit'>(),
  name = ref(''),
  spaceId = ref<number>()
function edit(s?: { name: string; id: number }) {
  name.value = s?.name || ''
  spaceId.value = s?.id
  dialog.value = 'edit'
}
async function save() {
  if (!name.value.trim()) return
  const id = await change({ kind: 'space', id: spaceId.value, name: name.value.trim() })
  if (id) {
    scope.value = id
    dialog.value = undefined
  }
}
const query = ref('')
const filter = ref<'all' | 'pinned' | 'unread' | 'due'>('all')
const now = ref(new Date())
const refresh = () => {
  now.value = new Date()
}
const tick = window.setInterval(refresh, 60000)
window.addEventListener('focus', refresh)
onUnmounted(() => {
  clearInterval(tick)
  window.removeEventListener('focus', refresh)
})
const today = computed(() => dayKey(now.value))
const hints = computed(() => {
  const dates = new Map<number, CalendarEntry>(),
    counts = new Map<number, number>()
  const parents = new Map(data.value.tasks.map((t) => [t.id, t.title]))
  for (const d of data.value.dates) {
    if (!d.task || d.acknowledged || (d.day < today.value && d.kind !== '截止')) continue
    const prior = dates.get(d.task)
    if (!prior || d.day + d.time < prior.day + prior.time) dates.set(d.task, d)
  }
  for (const c of data.value.comments) counts.set(c.task, (counts.get(c.task) ?? 0) + 1)
  return new Map(
    data.value.tasks.map((t) => {
      const d = t.status === 'done' ? undefined : dates.get(t.id)
      const due = !!d && d.day <= today.value
      return [
        t.id,
        {
          date: d ? d.day + d.time : '',
          due,
          when: d ? (d.day === today.value ? tr('today') : displayDay(d.day)) + ' ' + d.time : '',
          parent: t.parent ? parents.get(t.parent) : '',
          comments: counts.get(t.id) ?? 0,
          progress: t.checklist?.length
            ? t.checklist.filter((v) => v.done).length + '/' + t.checklist.length
            : '',
        },
      ]
    }),
  )
})
const groups = computed(() => {
  const tasks = findTasks(data.value, query.value)
    .filter((t) => {
      if (archived.value) return t.archived
      if (t.archived || (current.value && current.value.id !== t.space)) return false
      if (filter.value === 'pinned') return t.pinned
      if (filter.value === 'unread') return props.unread.has(t.id)
      if (filter.value === 'due') return hints.value.get(t.id)?.due
      return true
    })
    .sort(
      (a, b) =>
        Number(b.pinned) - Number(a.pinned) ||
        (hints.value.get(a.id)?.date || 'z').localeCompare(hints.value.get(b.id)?.date || 'z') ||
        b.updated - a.updated,
    )
  return archived.value
    ? [{ status: null, title: tr('archivedTasks'), tasks }]
    : statuses.map((status) => ({
        status,
        title: states[status],
        tasks: tasks.filter((t) => t.status === status),
      }))
})
const filtered = computed(() => (!archived.value && filter.value !== 'all') || !!query.value.trim())
const filters = computed(() => ({
  all: tr('allTasks'),
  pinned: tr('pinned'),
  unread: tr('newResults'),
  due: tr('dueTodayOrOverdue'),
}))
const board = computed(() => !archived.value && layout.value === 'board')
// Keep drop targets on the board. The list only needs populated groups.
const visibleGroups = computed(() =>
  board.value ? groups.value : groups.value.filter((g) => g.tasks.length),
)
async function move(t: Task, status: Status) {
  if (t.status === status || writing.value || t.archived || !statuses.includes(status)) return
  await change({ kind: 'edit', id: t.id, title: t.title, status, revision: t.revision })
}

// Pointer capture keeps cross-column moves working in webviews with native file drop.
let origin: { id: number; x: number; y: number; task: Task } | undefined
const moving = ref<{ x: number; y: number; task: Task; over?: Status }>()
let suppress = false
function grab(e: PointerEvent, t: Task) {
  suppress = false
  if (!board.value || writing.value || e.button !== 0 || !e.isPrimary) return
  origin = { id: e.pointerId, x: e.clientX, y: e.clientY, task: t }
  ;(e.currentTarget as HTMLElement).setPointerCapture(e.pointerId)
}
function drag(e: PointerEvent) {
  if (!origin || origin.id !== e.pointerId) return
  if (!moving.value && Math.hypot(e.clientX - origin.x, e.clientY - origin.y) < 6) return
  suppress = true
  const root = (e.currentTarget as HTMLElement).closest('.board')
  if (!root) return
  const box = root.getBoundingClientRect()
  if (e.clientX < box.left + 28) root.scrollLeft -= 20
  if (e.clientX > box.right - 28) root.scrollLeft += 20
  const lane = document.elementFromPoint(e.clientX, e.clientY)?.closest<HTMLElement>('[data-lane]')
  const over = lane?.dataset.lane as Status | undefined
  moving.value = {
    x: Math.min(e.clientX + 8, window.innerWidth - 212),
    y: e.clientY + 6,
    task: origin.task,
    over,
  }
}
function drop(e: PointerEvent) {
  if (moving.value && origin?.id === e.pointerId) {
    drag(e)
    if (moving.value.over) void move(moving.value.task, moving.value.over)
  }
  cancel()
}
function cancel() {
  origin = undefined
  moving.value = undefined
}
function openCard(e: MouseEvent, id: number) {
  if (!suppress || e.detail === 0) emit('open', id)
  suppress = false
}
function escape(e: KeyboardEvent) {
  if (e.key === 'Escape') cancel()
}
window.addEventListener('keydown', escape)
window.addEventListener('blur', cancel)
onUnmounted(() => {
  window.removeEventListener('keydown', escape)
  window.removeEventListener('blur', cancel)
})
</script>
<template>
  <section class="work">
    <div class="bar line">
      <button v-if="!archived" class="ghost" @click="dialog = 'choose'">
        <SpaceLabel v-if="current" :id="current.id" /><template v-else
          ><Layers2 />{{ tr('allSpaces') }}</template
        ><ChevronDown :size="14" />
      </button>
      <span class="grow" />
      <div class="find-group">
        <div class="task-search">
          <Search :size="15" /><Input
            type="search"
            v-model="query"
            :placeholder="tr('findTask')"
            :aria-label="tr('findTask')"
          />
        </div>
        <label
          v-if="!archived"
          class="task-filter"
          :class="{ filtered: filter !== 'all' }"
          :title="filters[filter]"
        >
          <SlidersHorizontal :size="16" /><span v-if="filter !== 'all'">{{ filters[filter] }}</span>
          <select v-model="filter" :aria-label="tr('filterTasks')">
            <option v-for="(text, key) in filters" :key="key" :value="key">{{ text }}</option>
          </select>
        </label>
      </div>
      <template v-if="!archived">
        <div class="seg">
          <button
            v-for="mode in ['board', 'list'] as const"
            :key="mode"
            :aria-label="tr(mode)"
            :aria-pressed="layout === mode"
            :title="tr(mode)"
            :class="{ on: layout === mode }"
            @click="layout = mode"
          >
            <component :is="mode === 'board' ? Columns3 : Rows3" :size="16" />
          </button>
        </div>
        <Button variant="primary" @click="emit('create', current?.id ?? null)"
          ><Plus :size="15" />{{ tr('newTask') }}</Button
        >
      </template>
    </div>
    <div :class="board ? 'board' : 'list'">
      <section
        v-for="g in visibleGroups"
        :key="g.title"
        :data-lane="g.status"
        :aria-label="g.title"
        :class="{
          target: g.status && moving?.over === g.status && moving.task.status !== g.status,
        }"
      >
        <h4 v-if="g.status">
          <StatusMark :status="g.status" compact :size="16" />{{ g.title
          }}<small>{{ g.tasks.length }}</small>
          <span class="grow" />
          <Button
            variant="icon"
            :aria-label="tr('addToColumn') + g.title"
            :title="tr('addToColumn') + g.title"
            @click="emit('create', current?.id ?? null, g.status)"
            ><Plus :size="16"
          /></Button>
        </h4>
        <div
          v-for="t in g.tasks"
          :key="t.id"
          class="task-row"
          :class="{ pulling: moving?.task.id === t.id }"
        >
          <button
            class="ticket"
            :data-state="g.status"
            @pointerdown="grab($event, t)"
            @pointermove="drag"
            @pointerup="drop"
            @pointercancel="cancel"
            @lostpointercapture="cancel"
            @click="openCard($event, t.id)"
          >
            <span class="task-identity">
              <span class="task-number">{{ taskNumber(t.id) }}</span>
              <Pin v-if="t.pinned" :size="12" />
              <span
                v-if="unread.has(t.id)"
                class="unread-dot"
                :aria-label="tr('newResults')"
                :title="tr('newResults')"
              ></span>
              <SpaceLabel v-if="t.space && (!current || !board)" :id="t.space" />
            </span>
            <b>{{ t.title }}</b>
            <span v-if="t.description || t.properties?.['下一步']" class="desc">{{
              t.properties?.['下一步'] || t.description
            }}</span>
            <span
              v-if="
                hints.get(t.id)?.date ||
                hints.get(t.id)?.progress ||
                hints.get(t.id)?.comments ||
                hints.get(t.id)?.parent
              "
              class="meta"
            >
              <span v-if="hints.get(t.id)?.progress"
                ><ListChecks :size="14" />{{ hints.get(t.id)?.progress }}</span
              >
              <span v-if="hints.get(t.id)?.comments"
                ><MessagesSquare :size="13" />{{ hints.get(t.id)?.comments }}</span
              >
              <span
                v-if="hints.get(t.id)?.when"
                class="meta-date"
                :class="{ due: hints.get(t.id)?.due }"
                ><CalendarClock :size="13" />{{ hints.get(t.id)?.when }}</span
              >
              <span v-else-if="hints.get(t.id)?.parent" class="meta-parent"
                ><CornerDownRight :size="13" /><span class="ell">{{
                  hints.get(t.id)?.parent
                }}</span></span
              >
            </span>
          </button>
          <label v-if="!archived" class="move-task" :title="tr('moveTask')">
            <Ellipsis :size="16" />
            <select
              :value="t.status"
              :aria-label="tr('moveTask') + ' · ' + t.title"
              :disabled="writing"
              @change="
                (e) => {
                  const el = e.target as HTMLSelectElement
                  const status = el.value as Status
                  el.value = t.status
                  move(t, status)
                }
              "
            >
              <option v-for="(text, key) in states" :key="key" :value="key">{{ text }}</option>
            </select>
          </label>
        </div>
        <button
          v-if="!g.tasks.length && g.status && !filtered"
          class="new-in-column"
          @click="emit('create', current?.id ?? null, g.status)"
        >
          <Plus :size="14" />{{ tr('addCard') }}
        </button>
      </section>
      <div v-if="!visibleGroups.length" class="empty">
        {{ filtered ? tr('noMatchingTasks') : archived ? tr('noArchivedTasks') : tr('noTasksYet') }}
      </div>
    </div>
    <div
      v-if="moving"
      class="drag-preview"
      :style="{ left: moving.x + 'px', top: moving.y + 'px' }"
    >
      {{ moving.task.title }}
    </div>
  </section>
  <Dialog v-if="dialog === 'choose'" :title="tr('switchSpace')" @close="dialog = undefined">
    <div class="dbody">
      <button
        class="row"
        @click="
          () => {
            scope = 0
            dialog = undefined
          }
        "
      >
        <Layers2 />{{ tr('allSpaces') }}<span class="grow" /><Check v-if="!current" />
      </button>
      <div class="line" v-for="s in data.spaces" :key="s.id">
        <button
          class="row grow"
          @click="
            () => {
              scope = s.id
              dialog = undefined
            }
          "
        >
          <SpaceLabel :id="s.id" /><span class="grow" /><Check v-if="scope === s.id" /></button
        ><button class="icon" :aria-label="tr('renameSpace')" @click="edit(s)">
          <Pencil :size="15" />
        </button>
      </div>
      <button class="link" @click="edit()"><Plus />{{ tr('newSpace') }}</button>
    </div></Dialog
  >
  <Dialog
    v-else-if="dialog === 'edit'"
    :title="spaceId ? tr('renameSpace') : tr('newSpace')"
    :error="error"
    @close="dialog = 'choose'"
    ><form @submit.prevent="save">
      <div class="dbody">
        <label
          >{{ tr('spaceName') }}<Input autofocus v-model="name" required maxlength="50"
        /></label>
      </div>
      <footer class="dfoot">
        <button class="primary" type="submit" :disabled="writing || !name.trim()">
          {{ tr('save') }}
        </button>
      </footer>
    </form></Dialog
  >
</template>

<style scoped>
.work {
  padding: 10px 22px 18px;
  height: 100%;
  min-height: 0;
  display: flex;
  flex-direction: column;
  container-type: inline-size;
}
.work .bar {
  display: flex;
  align-items: center;
  gap: 12px;
  flex: none;
  flex-wrap: nowrap;
  min-height: 34px;
  margin-bottom: 16px;
}
.work .bar .ghost {
  height: 34px;
  max-width: 34%;
  flex-shrink: 1;
  min-width: 0;
  overflow: hidden;
  padding: 0 6px;
  margin-left: -4px;
  display: inline-flex;
  font-size: 16px;
  align-items: center;
  white-space: nowrap;
  gap: 7px;
}
.work .bar .ghost svg {
  flex-shrink: 0;
}
.work .bar .ghost :deep(.space) {
  font-size: 16px;
  display: block;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}
.find-group {
  display: flex;
  align-items: center;
  flex: 0 1 auto;
  min-width: 120px;
  height: 34px;
  border: 1px solid var(--line);
  border-radius: 10px;
  background: var(--canvas);
  overflow: hidden;
}
.find-group:has(input:focus) {
  border-color: var(--control-line);
}
.task-search {
  display: flex;
  position: relative;
  align-items: center;
  width: clamp(135px, 14vw, 190px);
  min-width: 88px;
}
.task-search svg {
  position: absolute;
  left: 10px;
  color: var(--muted);
  pointer-events: none;
}
.task-search input {
  border: none;
  background: transparent;
  font-size: 13px;
  padding: 0 6px 0 32px;
  height: 32px;
  min-width: 0;
}
.work .seg {
  display: flex;
  align-items: center;
  margin: 0;
  background: var(--soft);
  height: 34px;
  padding: 3px;
  border-radius: 10px;
  flex: none;
}
.work .seg button {
  height: 28px;
  border-radius: 8px;
  width: 32px;
  display: grid;
  place-items: center;
  padding: 0;
}
.work .primary {
  height: 34px;
  flex: none;
  line-height: 1;
  font-size: 13px;
  gap: 5px;
  white-space: nowrap;
}
.task-filter {
  flex: none;
  margin: 0 2px;
}
.task-filter::before {
  content: '';
  position: absolute;
  height: 14px;
  left: -2px;
  width: 1px;
  background: var(--line);
}
.task-filter,
.move-task {
  display: flex;
  align-items: center;
  justify-content: center;
  position: relative;
  cursor: pointer;
  width: 32px;
  height: 32px;
  gap: 6px;
  color: var(--muted);
  border-radius: 9px;
}
.task-filter.filtered,
.task-filter:hover,
.move-task:hover {
  background: var(--soft);
  color: var(--ink);
}
.find-group .task-filter {
  height: 28px;
  width: 30px;
  border-radius: 7px;
}
.find-group .task-filter.filtered {
  width: auto;
  padding: 0 9px;
  font-size: 12px;
}
.task-filter select,
.move-task select {
  position: absolute;
  inset: 0;
  width: 100%;
  height: 100%;
  padding: 0;
  margin: 0;
  cursor: pointer;
  opacity: 0;
}
:root:not([data-umi-pointer]) :is(.task-filter, .move-task):has(select:focus-visible) {
  box-shadow: inset 0 0 0 2px var(--focus);
}
.board,
.list {
  flex: 1;
  min-height: 0;
  overflow: auto;
  scrollbar-width: thin;
  overscroll-behavior: contain;
  padding-bottom: 4px;
}
.board {
  display: grid;
  grid-template-columns: repeat(4, minmax(208px, 1fr));
  gap: 12px;
  align-items: stretch;
}
.board > section {
  min-width: 0;
  background: var(--canvas);
  border: 1px solid var(--soft);
  border-radius: 16px;
  padding: 0 8px 8px;
}
.board > section.target {
  background: var(--tint);
  border-color: var(--line-strong);
}
.work h4 {
  position: sticky;
  top: 0;
  display: flex;
  align-items: center;
  gap: 7px;
  font-size: 13px;
  line-height: 1.3;
  font-weight: 600;
  min-height: 48px;
  margin: 0;
  z-index: 1;
  background: inherit;
  padding-left: 6px;
  border-radius: 14px;
}
.work h4 small {
  color: var(--muted);
  font-size: 12px;
  font-weight: 450;
  font-variant-numeric: tabular-nums;
}
.work h4 .icon {
  width: 27px;
  height: 27px;
  color: var(--muted);
}
.task-row {
  position: relative;
  min-width: 0;
}
.board .task-row {
  margin-bottom: 9px;
}
.ticket {
  display: flex;
  flex-direction: column;
  align-items: stretch;
  gap: 6px;
  text-align: left;
  width: 100%;
  min-width: 0;
  background: var(--sheet);
  padding: 13px 14px;
  user-select: none;
}
.board .ticket {
  border-radius: 12px;
  border: 1px solid var(--line);
  box-shadow: 0 1px 2px var(--shadow-faint);
  touch-action: pan-y;
  cursor: grab;
}
.board .ticket:hover {
  border-color: var(--control-line);
  box-shadow: 0 2px 6px var(--shadow-soft);
}
.ticket b {
  font-weight: 570;
  font-size: 14px;
  line-height: 1.55;
  overflow-wrap: anywhere;
}
.board .ticket b,
.ticket .desc {
  display: -webkit-box;
  -webkit-box-orient: vertical;
  -webkit-line-clamp: 3;
  overflow: hidden;
}
.ticket .desc {
  font-size: 12.5px;
  line-height: 1.55;
  color: var(--muted);
  -webkit-line-clamp: 2;
  overflow-wrap: anywhere;
}
.ticket[data-state='done'] b {
  color: var(--muted);
  font-weight: 500;
}
.task-identity,
.ticket .meta,
.ticket .meta > span {
  display: flex;
  align-items: center;
  min-width: 0;
  gap: 6px;
  font-size: 11.5px;
  line-height: 1.5;
  color: var(--muted);
  font-variant-numeric: tabular-nums;
}
.task-identity {
  padding-right: 18px;
  white-space: nowrap;
  overflow: hidden;
}
.task-identity :deep(.space) {
  display: block;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
  font-size: 11.5px;
}
.task-identity :deep(.space i) {
  display: none;
}
.task-identity :deep(.space:before) {
  content: '·';
  margin-right: 6px;
}
.unread-dot {
  width: 7px;
  height: 7px;
  flex: none;
  border-radius: 50%;
  background: var(--signal);
}
.ticket .meta {
  gap: 11px;
  flex-wrap: wrap;
  margin: 4px 0 0;
}
.ticket .meta > span {
  gap: 4px;
  white-space: nowrap;
}
.ticket .meta .meta-date {
  margin-left: auto;
}
.ticket .meta .meta-parent {
  max-width: 100%;
}
.move-task {
  position: absolute;
  top: 8px;
  right: 6px;
  width: 25px;
  height: 25px;
  opacity: 0;
}
.task-row:is(:hover, :focus-within) .move-task {
  opacity: 1;
}
.new-in-column {
  display: flex;
  width: 100%;
  gap: 6px;
  padding: 9px;
  border-radius: 10px;
  font-size: 12.5px;
  color: var(--muted);
  justify-content: flex-start;
}
.new-in-column:hover,
.list .ticket:hover {
  background: var(--hover);
}
.list section {
  background: var(--sheet);
}
.list h4 {
  padding-left: 9px;
}
.list .task-row {
  border-top: 1px solid var(--line);
}
.list .ticket {
  display: grid;
  grid-template-columns: minmax(84px, 18%) minmax(120px, 1.4fr) minmax(64px, 1fr) minmax(
      104px,
      auto
    );
  align-items: center;
  gap: 12px;
  min-height: 48px;
  padding: 10px 40px 10px 10px;
  border-radius: 8px;
}
.list .ticket .task-identity {
  padding: 0;
}
.list .ticket .desc {
  display: block;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.list .ticket .meta {
  grid-column: 4;
  justify-content: flex-end;
  margin: 0;
}
.list .move-task {
  top: 50%;
  transform: translateY(-50%);
}
.list .empty {
  text-align: left;
  padding: 8px;
}
.drag-preview {
  position: fixed;
  pointer-events: none;
  width: 200px;
  padding: 14px;
  background: var(--sheet);
  border: 1px solid var(--line);
  box-shadow: 0 9px 28px var(--shadow-strong);
  border-radius: 13px;
  font-size: 14px;
  max-height: 95px;
  overflow: hidden;
  overflow-wrap: anywhere;
  z-index: 15;
  transform: rotate(2deg);
}
.pulling {
  opacity: 0.45;
}
@container (max-width:800px) {
  .work .bar {
    gap: 8px;
  }
  .task-filter.filtered span {
    display: none;
  }
  .work .bar .ghost {
    max-width: 27%;
  }
  .task-search {
    width: 130px;
  }
  .list .ticket .desc {
    display: none;
  }
  .list .ticket {
    grid-template-columns: 100px minmax(100px, 1fr) minmax(0, 0px) auto;
    gap: 6px;
  }
}
</style>
