<script setup lang="ts">
import { tr } from './i18n'
import { ref, computed } from 'vue'
import {
  Archive,
  CalendarClock,
  MessagesSquare,
  CornerDownRight,
  ArrowLeft,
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
import { states, statuses, displayDay, dayKey, taskNumber } from './domain'
import Dialog from './ui/Dialog.vue'
import StatusMark from './ui/StatusMark.vue'
import SpaceLabel from './ui/SpaceLabel.vue'
import { saved } from './prefs'
defineProps<{ unread: Set<number> }>()
defineEmits<{ create: [space: number | null]; open: [id: number] }>()
const { data, change, writing, error } = workspace()
const scope = saved('scope', 0),
  layout = saved('layout', 'board'),
  archived = ref(false)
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
const groups = computed(() => {
  const tasks = data.value.tasks.filter((t) =>
    archived.value ? t.archived : !t.archived && (!current.value || current.value.id === t.space),
  )
  return archived.value
    ? [{ status: null, title: tr('dismissed'), tasks }]
    : statuses.map((status) => ({
        status,
        title: states[status],
        tasks: tasks.filter((t) => t.status === status),
      }))
})
const hints = computed(
  () =>
    new Map(
      data.value.tasks.map((t) => {
        const c = data.value.comments.filter((c) => c.task === t.id),
          d = data.value.dates.find((d) => d.task === t.id && d.day >= dayKey(new Date())),
          parent = data.value.tasks.find((p) => p.id === t.parent)
        return [
          t.id,
          {
            comments: c.length,
            parent: parent?.title,
            when: d && t.status !== 'done' ? displayDay(d.day) + ' ' + d.time : '',
            today: d?.day === dayKey(new Date()),
          },
        ]
      }),
    ),
)
</script>
<template>
  <section class="work">
    <div class="bar line">
      <button v-if="archived" class="ghost" @click="archived = false">
        <ArrowLeft :size="15" />{{ tr('backToTasks') }}
      </button>
      <button v-else class="ghost" @click="dialog = 'choose'">
        <SpaceLabel v-if="current" :id="current.id" /><template v-else
          ><Layers2 />{{ tr('allSpaces') }}</template
        ><ChevronDown :size="14" />
      </button>
      <span class="grow" />
      <div class="seg">
        <button :class="{ on: layout === 'board' }" @click="layout = 'board'">
          <Columns3 :size="15" />{{ tr('board') }}</button
        ><button :class="{ on: layout === 'list' }" @click="layout = 'list'">
          <Rows3 :size="15" />{{ tr('list') }}
        </button>
      </div>
      <b v-if="archived">{{ tr('archive') }}</b><template v-else
        ><button class="icon" :aria-label="tr('viewArchive')" @click="archived = true">
          <Archive /></button
        ><button class="primary" @click="$emit('create', current?.id ?? null)">
          <Plus :size="15" />{{ tr('newTask') }}
        </button></template
      >
    </div>
    <div :class="archived ? 'list' : layout">
      <section v-for="g in groups" :key="g.title" :aria-label="g.title">
        <h4 v-if="g.status" :class="'s' + statuses.indexOf(g.status)">
          <StatusMark :status="g.status" compact :size="16" />{{ g.title
          }}<small>{{ g.tasks.length }}</small>
        </h4>
        <button
          v-for="t in g.tasks"
          :key="t.id"
          :data-state="g.status"
          class="ticket"
          @click="$emit('open', t.id)"
        >
          <span class="line"
            ><SpaceLabel :id="t.space" /><span v-if="unread.has(t.id)" class="freshResult">{{
              tr('newResults')
            }}</span
            ><Pin v-else-if="t.pinned" :size="13"
          /></span>
          <b>{{ t.title }}</b><span class="desc">{{ t.description }}</span
          ><span class="meta">
            <span class="task-number">{{ taskNumber(t.id) }}</span>
            <span class="meta-comments" v-if="hints.get(t.id)?.comments"
              ><MessagesSquare :size="13" />{{ hints.get(t.id)?.comments }}</span
            >
            <span
              v-if="hints.get(t.id)?.when"
              class="meta-date"
              :class="{ due: hints.get(t.id)?.today }"
              ><CalendarClock :size="13" />{{ hints.get(t.id)?.when }}</span
            >
            <span v-else-if="hints.get(t.id)?.parent" class="meta-parent"
              ><CornerDownRight :size="13" /><span class="ell">{{
                hints.get(t.id)?.parent
              }}</span></span
            >
            <span v-else-if="!hints.get(t.id)?.comments && t.source">{{ tr('fromChat') }}</span>
          </span>
        </button>
        <div v-if="!g.tasks.length" class="empty">{{ tr('noTasksYet') }}</div>
      </section>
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
          >{{ tr('spaceName') }}<input autofocus v-model="name" required maxlength="50"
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
