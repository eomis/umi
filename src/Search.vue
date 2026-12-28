<script setup lang="ts">
import { computed, ref, nextTick, watch } from 'vue'
import { ArrowRight } from '@lucide/vue'
import { tr, label } from './i18n'
import { workspace } from './workspace'
import { taskNumber, findTasks, type Material, type CalendarEntry } from './domain'
import Dialog from './ui/Dialog.vue'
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
const group = ref<(typeof groups)[number]>('all')
function excerpt(body: string, q: string) {
  const index = body.toLowerCase().indexOf(q)
  const start = Math.max(0, index - 20)
  return (start ? '…' : '') + body.slice(start, start + 150)
}
const results = computed(() => {
  const ws = data.value,
    q = query.value.trim().toLowerCase()
  const matches = (s: string) => s.toLowerCase().includes(q)
  const tasks = new Map(ws.tasks.map((t) => [t.id, t.title]))
  const parent = (id: number | null) =>
    id ? tr('resultTask') + ' ' + taskNumber(id) + ' · ' + (tasks.get(id) ?? '') : ''
  const hits: { key: string; title: string; label: string; context?: string; act: () => void }[] =
    []
  const include = (key: (typeof groups)[number]) => group.value === 'all' || key === group.value
  if (include('tasks'))
    for (const t of findTasks({ ...ws, messages: [], comments: [] }, q)) {
      hits.push({
        key: 't' + t.id,
        title: t.title,
        label: (t.archived ? tr('archive') : tr('tasks')) + ' ' + taskNumber(t.id),
        act: () => emit('open', t.id),
      })
    }
  if (include('comments'))
    for (const c of [...ws.comments].reverse()) {
      if (matches(c.body))
        hits.push({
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
  <Dialog :title="tr('search')" @close="emit('close')">
    <div class="dbody" ref="list">
      <input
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
      <div class="scopes">
        <button
          v-for="g in groups"
          :key="g"
          class="ghost"
          :aria-pressed="group === g"
          @click="filter(g)"
        >
          {{ tr(g) }}
        </button>
      </div>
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
          @click="
            () => {
              selected = i
              r.act()
            }
          "
        >
          <small>{{ r.label }}</small>
          <span class="hit-text"
            ><span class="ell">{{ r.title }}</span
            ><small v-if="r.context" class="ell">{{ r.context }}</small></span
          >
          <ArrowRight :size="14" aria-hidden="true" />
        </button>
      </div>
      <button v-if="results.length > limit" class="ghost" @click="limit += 40">
        {{ tr('moreHits') }}
      </button>
      <div class="empty" v-if="!results.length">{{ tr('noMatches') }}</div>
    </div></Dialog
  >
</template>
<style scoped>
.scopes {
  display: flex;
  flex-wrap: wrap;
  margin: 10px 0;
  gap: 2px;
}
.scopes button {
  font-size: 12px;
  padding: 5px 8px;
}
.scopes [aria-pressed='true'],
.row.active {
  background: var(--soft);
  color: var(--ink);
}
#hits .row {
  padding: 12px;
  border-radius: var(--control-radius);
  border: none;
  margin-block: 2px;
}
.hit-text {
  display: grid;
  grid-template-columns: minmax(0, 1fr);
  flex: 1;
  min-width: 0;
  gap: 2px;
  text-align: left;
}
.hit-text small {
  font-size: 12px;
}
.row.active {
  box-shadow: inset 2px 0 var(--ink);
}
.row.active:focus-visible {
  box-shadow: none;
  outline: 2px solid var(--focus);
  outline-offset: -2px;
}
.row > small {
  white-space: nowrap;
  flex: none;
  color: var(--muted);
}
.row svg {
  margin-left: auto;
  flex: none;
}
</style>
