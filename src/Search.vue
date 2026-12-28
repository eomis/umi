<script setup lang="ts">
import { computed, ref, nextTick, watch } from 'vue'
import { CalendarDays, FileText, MessageCircle, MessagesSquare, Search } from '@lucide/vue'
import { tr, label } from './i18n'
import { workspace } from './workspace'
import {
  taskNumber,
  findTasks,
  type Material,
  type CalendarEntry,
  type Task,
  type Status,
} from './domain'
import Dialog from './ui/Dialog.vue'
import StatusMark from './ui/StatusMark.vue'
const props = defineProps<{ recent?: Task[] }>()
const emit = defineEmits<{
  close: []
  open: [id: number, comment?: number]
  origin: [id: number]
  edit: [kind: 'date' | 'document', item: Material | CalendarEntry]
}>()
const { data } = workspace()
const input = ref<HTMLInputElement>()
const query = ref(''),
  selected = ref(0),
  limit = ref(40),
  list = ref<HTMLElement>()
const groups = ['all', 'tasks', 'comments', 'chat', 'calendar', 'library'] as const
type Group = (typeof groups)[number]
const group = ref<Group>('all')
const showRecent = computed(() => !query.value.trim() && group.value === 'all')
const icons = { c: MessagesSquare, m: MessageCircle, d: CalendarDays, f: FileText }
type Hit = {
  key: string
  title: string
  label: string
  context?: string
  status?: Status
  icon?: (typeof icons)[keyof typeof icons]
  act: () => void
}
function taskHit(t: Task): Hit {
  return {
    key: 't' + t.id,
    title: t.title,
    label: (t.archived ? tr('archive') + ' · ' : '') + taskNumber(t.id),
    status: t.status,
    act: () => emit('open', t.id),
  }
}
function excerpt(body: string, q: string) {
  const index = body.toLowerCase().indexOf(q)
  const start = Math.max(0, index - 20)
  return (start ? '…' : '') + body.slice(start, start + 150)
}
const results = computed(() => {
  const ws = data.value,
    q = query.value.trim().toLowerCase()
  if (showRecent.value)
    return (props.recent ?? ws.tasks.filter((t) => !t.archived).slice(0, 5)).map(taskHit)
  const matches = (s: string) => s.toLowerCase().includes(q)
  const tasks = new Map(ws.tasks.map((t) => [t.id, t.title]))
  const parent = (id: number | null) =>
    id ? tr('resultTask') + ' ' + taskNumber(id) + ' · ' + (tasks.get(id) ?? '') : ''
  const hits: Hit[] = []
  const include = (key: (typeof groups)[number]) => group.value === 'all' || key === group.value
  if (include('tasks'))
    for (const t of findTasks({ ...ws, messages: [], comments: [] }, q)) {
      hits.push(taskHit(t))
    }
  if (include('comments'))
    for (const c of [...ws.comments].reverse()) {
      if (matches(c.body))
        hits.push({
          icon: icons.c,
          key: 'c' + c.id,
          title: excerpt(c.body, q),
          label: tr('comments'),
          context: parent(c.task),
          act: () => emit('open', c.task, c.id),
        })
    }
  if (include('chat'))
    for (const m of [...ws.messages].reverse()) {
      if (matches(m.body))
        hits.push({
          icon: icons.m,
          key: 'm' + m.id,
          title: excerpt(m.body, q),
          label: tr('chat'),
          context: parent(m.task),
          act: () => emit('origin', m.id),
        })
    }
  if (include('calendar'))
    for (const d of ws.dates) {
      if (matches(d.title + ' ' + d.day + ' ' + d.time + ' ' + label(d.kind)))
        hits.push({
          icon: icons.d,
          key: 'd' + d.id,
          title: d.day + ' ' + d.time + ' · ' + d.title,
          label: tr('calendar'),
          context: parent(d.task),
          act: () => emit('edit', 'date', d),
        })
    }
  if (include('library'))
    for (const d of ws.docs) {
      if (matches(d.title + ' ' + d.body))
        hits.push({
          icon: icons.f,
          key: 'f' + d.id,
          title: matches(d.title) ? d.title : d.title + ' · ' + excerpt(d.body, q),
          label: tr('library'),
          context: parent(d.task),
          act: () => emit('edit', 'document', d),
        })
    }
  return hits
})
function filter(g: typeof group.value) {
  group.value = g
  input.value?.focus()
}
watch([query, group], () => {
  selected.value = 0
  limit.value = 40
  if (list.value) list.value.scrollTop = 0
})
function navigate(e: KeyboardEvent) {
  if (e.isComposing || e.keyCode === 229 || !results.value.length) return
  const field = e.target === input.value
  if (e.key === 'Enter') {
    e.preventDefault()
    results.value[selected.value]?.act()
    return
  }
  if (
    !['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(e.key) ||
    (field && ['Home', 'End'].includes(e.key))
  )
    return
  e.preventDefault()
  selected.value =
    e.key === 'Home'
      ? 0
      : e.key === 'End'
        ? results.value.length - 1
        : (selected.value + (e.key === 'ArrowDown' ? 1 : -1) + results.value.length) %
          results.value.length
  limit.value = Math.max(limit.value, selected.value + 1)
  void nextTick(() => {
    const row = list.value?.querySelector<HTMLElement>('.active')
    if (!field) row?.focus({ preventScroll: true })
    row?.scrollIntoView({ block: 'nearest' })
  })
}
</script>
<template>
  <Dialog class="search-panel" :title="tr('search')" @close="emit('close')">
    <template #heading>
      <Search :size="19" aria-hidden="true" class="lens" />
      <input
        class="search-bar grow"
        ref="input"
        v-model="query"
        autofocus
        type="search"
        :placeholder="tr('searchTasksCommentsChatEventsAndFiles')"
        :aria-label="tr('searchFor')"
        @keydown="navigate"
        @keydown.esc.prevent.stop="!$event.isComposing && emit('close')"
        :aria-activedescendant="results[selected] ? 'hit-' + selected : undefined"
        aria-controls="hits"
        aria-autocomplete="list"
      />
    </template>
    <div class="scopes">
      <button v-for="g in groups" :key="g" :aria-pressed="group === g" @click="filter(g)">
        {{ tr(g) }}
      </button>
    </div>
    <div class="dbody" ref="list">
      <h4 v-if="showRecent && results.length">{{ tr('recentTasks') }}</h4>
      <div id="hits" role="listbox" :aria-label="tr('search')">
        <button
          v-for="(r, i) in results.slice(0, limit)"
          :id="'hit-' + i"
          :key="r.key"
          :aria-label="[r.label, r.context, r.title].filter(Boolean).join(' · ')"
          class="row"
          role="option"
          :aria-selected="selected === i"
          :class="{ active: selected === i }"
          @focus="selected = i"
          @keydown="navigate"
          @click="r.act()"
        >
          <StatusMark v-if="r.status" :status="r.status" compact :size="16" />
          <component v-else :is="r.icon" :size="16" class="i" aria-hidden="true" />
          <span class="hit-text">
            <span class="ell">{{ r.title }}</span>
            <small v-if="r.context" class="ell">{{ r.context }}</small>
          </span>
          <small>{{ r.label }}</small>
        </button>
      </div>
      <button v-if="results.length > limit" class="ghost" @click="limit += 40">
        {{ tr('moreHits') }}
      </button>
      <div class="empty" v-if="!results.length">
        {{ showRecent ? tr('noRecentTasks') : tr('noMatches') }}
      </div>
    </div>
  </Dialog>
</template>
<style scoped>
#app .search-panel.sheet {
  width: 620px;
  margin: clamp(60px, 15vh, 170px) auto auto;
  max-height: 70dvh;
  border-radius: 18px;
}
#app .search-panel :deep(.dhead) {
  padding: 13px 15px 7px 22px;
  gap: 13px;
}
.lens {
  color: var(--muted);
}
.search-panel .search-bar {
  min-width: 0;
  height: 36px;
  border: 0;
  box-shadow: none;
  font-size: 16px;
  border-radius: 0;
  background: none;
  padding: 0;
  appearance: none;
}
.search-bar::-webkit-search-cancel-button {
  appearance: none;
}
.scopes {
  display: flex;
  gap: 20px;
  flex: none;
  border-bottom: 1px solid var(--line);
  padding: 0 22px;
}
.scopes button {
  padding: 8px 1px;
  border-bottom: 2px solid transparent;
  font-size: 13px;
  color: var(--muted);
}
.scopes button:hover {
  color: var(--ink);
}
.scopes [aria-pressed='true'] {
  border-bottom-color: var(--ink);
  color: var(--ink);
  font-weight: 550;
}
.search-panel .dbody {
  padding: 9px 10px;
}
.search-panel h4 {
  font-weight: 500;
  font-size: 12px;
  color: var(--muted);
  margin: 4px 12px 6px;
}
#hits .row {
  padding: 10px 12px;
  border-radius: 10px;
  border: 0;
  gap: 11px;
}
.row.active {
  background: var(--soft);
}
.hit-text {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  flex: 1;
  min-width: 0;
  gap: 2px;
}
.row small {
  font-size: 12px;
  white-space: nowrap;
  color: var(--muted);
  font-variant-numeric: tabular-nums;
}
.search-panel .empty {
  font-size: 13px;
  padding: 28px;
}
</style>
