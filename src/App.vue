<script setup lang="ts">
import { tr, label as formatKind } from './i18n'
import { computed, ref, onMounted, onUnmounted, nextTick, watch } from 'vue'
import {
  ArrowLeft,
  Cable,
  Boxes,
  Laptop,
  Fingerprint,
  ShieldCheck,
  PanelsTopLeft,
  CalendarDays,
  FolderClosed,
  Search,
  X,
  History,
  Pin,
  Settings,
  ArrowRight,
  Bell,
  ChevronRight,
} from '@lucide/vue'
import { useWorkspace } from './workspace'
import {
  findTasks,
  itemTitle,
  type Message,
  type Task,
  type SettingsPage,
  type Material,
  type CalendarEntry,
} from './domain'
import StatusMark from './ui/StatusMark.vue'
import Dialog from './ui/Dialog.vue'
import Attention from './Attention.vue'
import { dueEntries } from './attention'
import UmiMark from './ui/UmiMark.vue'
import Chat from './Chat.vue'
import Board from './Board.vue'
import TaskDetail from './TaskDetail.vue'
import Library from './Library.vue'
import Connections from './Connections.vue'
import EntryEditor from './EntryEditor.vue'
import { saved, example, showExample } from './prefs'
const { data, error, ready, load, scan, change, writing, disconnected, reviewDue, activity } =
  useWorkspace()
const nav = computed(
  () =>
    [
      ['chat', null, tr('chat')],
      ['tasks', PanelsTopLeft, tr('tasks')],
      ['agenda', CalendarDays, tr('calendar')],
      ['files', FolderClosed, tr('library')],
    ] as const,
)
const config = computed(
  () =>
    [
      ['model', Cable, tr('connections'), tr('assistant')],
      ['agent', Boxes, 'Agents'],
      ['memory', Fingerprint, tr('memory'), tr('personal')],
      ['auth', ShieldCheck, tr('profileAccess')],
    ] as const,
)
type Screen = (typeof nav.value)[number][0]
const screen = ref<Screen>('chat'),
  settings = ref<SettingsPage>(),
  expanded = saved('recentPanel', false)
const panel = ref<'create' | 'search' | 'date' | 'document' | 'inbox'>(),
  query = ref(''),
  title = ref(''),
  description = ref(''),
  candidate = ref<Message>(),
  parent = ref<Task>(),
  space = ref<number | null>(null)
const current = ref<number>(),
  trail = ref<number[]>([]),
  whole = ref(false),
  entry = ref<Material | CalendarEntry>(),
  entryTask = ref<number | null>(null)
const selected = computed(() => data.value.tasks.find((t) => t.id === current.value))
const available = computed(() => data.value.tasks.filter((t) => !t.archived))
const recent = saved('recent', example ? [3, 4, 2, 6] : ([] as number[]))
const recentTasks = computed(() =>
  available.value
    .filter((t) => !t.pinned)
    .sort((a, b) => (recent.value.indexOf(a.id) + 1 || 99) - (recent.value.indexOf(b.id) + 1 || 99))
    .slice(0, 5),
)
const mine = computed(() => available.value.filter((t) => t.status === 'mine'))
const seen = saved('read', example ? { 1: 5, 2: 7 } : ({} as Record<number, number>))
const unread = computed(
  () =>
    new Set(
      data.value.comments
        .filter((c) => c.role === 'assistant' && c.id > (seen.value[c.task] || 0))
        .map((c) => c.task),
    ),
)
const inbox = computed(() => available.value.filter((t) => unread.value.has(t.id)))
const now = ref(new Date())
const clockTick = () => {
  now.value = new Date()
  if (due.value.some((d) => d.kind === '跟进' && d.task)) void reviewDue()
}
const due = computed(() => dueEntries(data.value, now.value))
const pending = computed(() => data.value.pending ?? [])
const count = computed(
  () =>
    due.value.length +
    inbox.value.length +
    pending.value.length +
    (data.value.jobs?.filter((j) => !!j.reason && j.state !== 'cancelled').length ?? 0),
)
const tick = window.setInterval(clockTick, 30000)
window.addEventListener('focus', clockTick)
onUnmounted(() => {
  clearInterval(tick)
  window.removeEventListener('focus', clockTick)
})
const mac = /Mac/.test(navigator.platform)
const chat = ref<InstanceType<typeof Chat>>()
const showingChat = computed(() => !settings.value && screen.value === 'chat')
const foreground = computed(() =>
  current.value || panel.value === 'inbox' ? undefined : activity.overall.value,
)
const mainTitle = computed(() =>
  settings.value
    ? tr('settings')
    : showingChat.value
      ? 'UMI'
      : nav.value.find((n) => n[0] === screen.value)?.[2],
)
const matches = (s: string) => s.toLowerCase().includes(query.value.trim().toLowerCase())
const results = computed(() => [
  ...findTasks(data.value, query.value).map((t) => ({
    key: 't' + t.id,
    title: t.title,
    label: t.archived ? tr('archive') : tr('tasks'),
    act: () => open(t.id),
  })),
  ...data.value.messages
    .filter((m) => matches(m.body))
    .reverse()
    .map((m) => ({ key: 'm' + m.id, title: m.body, label: tr('chat'), act: () => origin(m.id) })),
  ...data.value.docs
    .filter((d) => matches(d.title + ' ' + d.body))
    .map((d) => ({
      key: 'f' + d.id,
      title: d.title,
      label: tr('library'),
      act: () => editor('document', d),
    })),
  ...data.value.dates
    .filter((d) => matches(d.title + ' ' + d.day))
    .map((d) => ({
      key: 'd' + d.id,
      title: d.day + ' ' + d.title,
      label: formatKind(d.kind),
      act: () => editor('date', d),
    })),
])
function close() {
  panel.value = undefined
  error.value = ''
}
function back() {
  current.value = trail.value.pop()
  if (!current.value) whole.value = false
  close()
}
function leave() {
  current.value = undefined
  trail.value = []
  whole.value = false
  close()
}
function go(s: Screen) {
  leave()
  settings.value = undefined
  screen.value = s
}
function configure(k: SettingsPage) {
  if (k === 'model' && !example) void scan()
  leave()
  settings.value = k
}
function open(id: number, full = false, related = false) {
  close()
  if (related && current.value) trail.value.push(current.value)
  else trail.value = []
  current.value = id
  whole.value = full
  settings.value = undefined
  recent.value = [id, ...recent.value.filter((n) => n !== id)].slice(0, 30)
}
watch([current, () => data.value.comments], () => {
  if (current.value)
    seen.value[current.value] =
      data.value.comments.filter((c) => c.task === current.value).at(-1)?.id || 0
})
function createFrom(m?: Message, scope: number | null = null, root?: Task) {
  candidate.value = m
  title.value = m ? itemTitle(m.body) : ''
  description.value = m?.body.includes('\n') ? m.body : ''
  parent.value = root
  space.value = root?.space ?? scope
  panel.value = 'create'
}
async function create() {
  if (!title.value.trim()) return
  const id = await change({
    kind: 'create',
    title: title.value.trim(),
    description: description.value.trim(),
    source: candidate.value?.id ?? null,
    space: space.value ?? undefined,
    parent: parent.value?.id,
  })
  if (id) open(id, whole.value, !!parent.value)
}
function exitExample() {
  location.search = ''
}
function search() {
  query.value = ''
  panel.value = 'search'
}
function editor(
  kind: 'date' | 'document',
  item?: Material | CalendarEntry,
  task: number | null = null,
) {
  entry.value = item
  entryTask.value = task
  panel.value = kind
}
function origin(id: number) {
  go('chat')
  void nextTick(() => chat.value?.origin(id))
}
function keyboard(e: KeyboardEvent) {
  if (e.isComposing || document.querySelector('dialog[open]') || !ready.value) return
  if (e.key === 'Escape' && current.value) {
    back()
    return
  }
  if (!e.ctrlKey && !e.metaKey) return
  if (e.key.toLowerCase() === 'k') {
    e.preventDefault()
    search()
  }
  if (e.key.toLowerCase() === 'n' && screen.value === 'tasks' && !settings.value) {
    e.preventDefault()
    createFrom()
  }
}
async function start() {
  error.value = ''
  await load()
  if (ready.value) {
    clockTick()
    await scan()
  }
}
onMounted(() => {
  void start()
  window.addEventListener('keydown', keyboard)
})
onUnmounted(() => window.removeEventListener('keydown', keyboard))
</script>
<template>
  <aside id="nav" :class="{ configuration: settings, narrow: !settings && !expanded }">
    <div class="brand line" data-tauri-drag-region>
      <UmiMark
        v-if="settings || (expanded && screen !== 'chat')"
        wordmark
        :size="27"
        data-tauri-drag-region
      />
      <span class="grow" data-tauri-drag-region />
      <button
        v-if="!settings && expanded"
        class="icon"
        :aria-label="tr('hideRecentTasks')"
        @click="expanded = false"
      >
        <X :size="16" />
      </button>
    </div>
    <template v-if="settings">
      <button class="return-home" :aria-label="tr('backToUmi')" @click="settings = undefined">
        <ArrowLeft :size="16" />{{ tr('backToUmi') }}
      </button>
      <template v-for="[k, icon, label, group] in config" :key="k">
        <h5 v-if="group">{{ group }}</h5>
        <button
          class="nav"
          :aria-current="settings === k ? 'page' : undefined"
          :class="{ active: settings === k }"
          @click="settings = k"
        >
          <component :is="icon" class="i" :size="18" />{{ label }}
        </button>
      </template>
      <div class="settings-bottom">
        <button v-if="!example" class="nav" @click="showExample">
          <Laptop class="i" :size="17" />{{ tr('viewDemo') }}
        </button>
      </div>
    </template>
    <template v-else>
      <button
        class="finder"
        :aria-label="mac ? tr('searchK') : tr('searchCtrlK')"
        :title="mac ? tr('searchK') : tr('searchCtrlK')"
        @click="search"
      >
        <Search :size="expanded ? 16 : 19" /><span>{{ tr('search') }}</span
        ><kbd v-if="expanded">{{ mac ? '⌘' : 'Ctrl' }} K</kbd>
      </button>
      <button
        v-for="[k, icon, label] in nav"
        :data-nav="k"
        :key="k"
        :aria-current="(whole ? 'tasks' : screen) === k ? 'page' : undefined"
        class="nav"
        :class="{ active: (whole ? 'tasks' : screen) === k }"
        @click="go(k)"
      >
        <component v-if="icon" :is="icon" class="i" :size="expanded ? 18 : 20" />
        <img
          v-else
          class="nav-cat"
          :src="!whole && screen === 'chat' ? '/umi-mark-compact.svg' : '/umi-nav.svg'"
          :width="expanded ? 20 : 22"
          :height="expanded ? 20 : 22"
          alt=""
          draggable="false"
        /><span>{{ label }}</span
        ><span v-if="k === 'tasks' && mine.length" class="count">{{ mine.length }}</span>
      </button>
      <button
        v-if="!expanded && available.length"
        class="nav recent-button"
        @click="expanded = true"
        :title="tr('pinnedAndRecentTasks')"
        :aria-label="tr('showPinnedAndRecentTasks')"
      >
        <History class="i" :size="19" /><span>{{ tr('recent') }}</span>
      </button>
      <template v-if="expanded">
        <template
          v-for="group in [
            { name: tr('pinned'), items: available.filter((t) => t.pinned) },
            { name: tr('recentTasks'), items: recentTasks },
          ]"
          :key="group.name"
        >
          <h5 v-if="group.items.length">{{ group.name }}</h5>
          <button
            v-for="t in group.items"
            :key="t.id"
            class="sideitem"
            :title="t.title"
            :class="{ selected: current === t.id, hasResult: unread.has(t.id) }"
            @click="open(t.id, true)"
          >
            <Pin v-if="t.pinned" class="i" :size="14" /><StatusMark
              v-else
              :status="t.status"
              compact
            /><span class="ell">{{ t.title }}</span>
          </button>
        </template>
      </template>
      <div class="profile">
        <button
          class="nav"
          :aria-label="tr('settings')"
          :title="tr('settings')"
          @click="configure('model')"
        >
          <Settings class="i" :size="expanded ? 18 : 20" /><b v-if="expanded">{{
            tr('settings')
          }}</b>
        </button>
      </div>
    </template>
  </aside>
  <div v-show="!whole" class="main" id="workspace">
    <header id="top" data-tauri-drag-region :class="{ minimal: !settings && !expanded }">
      <div v-if="showingChat" class="chat-identity" data-tauri-drag-region>
        <UmiMark
          :motion="current || panel === 'inbox' ? undefined : (foreground?.motion ?? 'idle')"
          :size="38"
          :alt="tr('umi')"
        />
        <small v-if="foreground && foreground.lane" class="agent-progress" role="status"
          >{{ tr('task') }} {{ foreground.label }}</small
        >
      </div>
      <strong v-else data-tauri-drag-region>{{ mainTitle }}</strong>
      <template v-if="settings"
        ><ChevronRight class="crumb" :size="14" /><span class="subpage" data-tauri-drag-region>{{
          config.find((c) => c[0] === settings)?.[2]
        }}</span></template
      >
      <span class="grow" data-tauri-drag-region />
      <button
        v-if="!showingChat && foreground"
        class="agent-progress"
        @click="panel = 'inbox'"
        :aria-label="tr('viewProgress')"
      >
        <UmiMark :motion="foreground.motion" :size="28" alt="" />{{ foreground.label }}
      </button>
      <span v-if="disconnected" class="live warn" role="status">{{
        tr('connectionUnavailableCheckSettings')
      }}</span>
      <button
        class="icon alert-button"
        v-if="!settings || count"
        :title="tr('updates')"
        :aria-description="count ? count + tr('updatesAlt') : tr('noUpdates')"
        :aria-label="tr('updates')"
        @click="panel = 'inbox'"
      >
        <Bell :size="17" /><span v-if="count" class="alert-count">{{
          count > 99 ? '99+' : count
        }}</span>
      </button>
      <button class="sample" v-if="example" @click="exitExample">{{ tr('exitDemo') }}</button>
    </header>
    <main v-if="!ready">
      <div class="empty">
        {{ error || tr('loading')
        }}<button class="btn retry" v-if="error" @click="start">{{ tr('retry') }}</button>
      </div>
    </main>
    <template v-else>
      <main v-if="settings" :key="settings">
        <Connections
          :page="settings"
          @navigate="configure"
          @origin="origin"
          @selected="settings = undefined"
        />
      </main>
      <Chat
        v-else-if="screen === 'chat'"
        ref="chat"
        :mine="mine"
        @open="open"
        @create="createFrom"
        @board="go('tasks')"
        @agenda="go('agenda')"
        @date="editor('date', $event)"
        @document="editor('document', $event)"
      />
      <main v-else-if="screen === 'tasks'">
        <Board :unread="unread" @open="open" @create="createFrom(undefined, $event)" />
      </main>
      <main v-else :key="screen"><Library :page="screen" @edit="editor" @open="open" /></main>
    </template>
  </div>
  <TaskDetail
    v-if="selected"
    :key="selected.id"
    :task="selected"
    :whole="whole"
    :can-back="!!trail.length"
    @close="leave"
    @back="back"
    @board="go('tasks')"
    @zoom="whole = !whole"
    @origin="origin"
    @open="open($event, whole, true)"
    @child="createFrom(undefined, null, selected)"
    @edit="editor"
  />
  <Dialog
    v-if="panel === 'create'"
    :title="parent ? tr('newSubtask') : tr('newTask')"
    @close="close"
    :error="error"
  >
    <form @submit.prevent="create">
      <div class="dbody">
        <p v-if="parent">{{ tr('parent') }} {{ parent.title }}</p>
        <label
          >{{ tr('taskTitle')
          }}<input
            v-model="title"
            maxlength="120"
            autofocus
            required
            :placeholder="tr('whatNeedsFollowingUp')"
        /></label>
        <label
          >{{ tr('description')
          }}<textarea
            v-model="description"
            maxlength="2000"
            rows="3"
            :placeholder="tr('addContextOrAnExpectedOutcome')"
          />
        </label>
        <label
          >{{ tr('space')
          }}<select v-model="space">
            <option :value="null">{{ tr('noSpace') }}</option>
            <option v-for="s in data.spaces" :key="s.id" :value="s.id">{{ s.name }}</option>
          </select></label
        >
      </div>
      <footer class="dfoot">
        <button type="button" class="btn" @click="close">{{ tr('cancel') }}</button><button
          class="primary"
          type="submit"
          :disabled="writing || !title.trim()"
        >
          {{ tr('createTask') }}
        </button>
      </footer>
    </form>
  </Dialog>
  <Dialog v-else-if="panel === 'search'" :title="tr('search')" @close="close"
    ><div class="dbody">
      <input
        v-model="query"
        autofocus
        type="search"
        :placeholder="tr('searchTasksCommentsChatEventsAndFiles')"
        :aria-label="tr('searchFor')"
      />
      <button v-for="r in results" :key="r.key" class="row" @click="r.act">
        <small>{{ r.label }}</small><span class="ell">{{ r.title }}</span
        ><ArrowRight :size="14" />
      </button>
      <div class="empty" v-if="!results.length">{{ tr('noMatches') }}</div>
    </div></Dialog
  >
  <Attention
    v-else-if="panel === 'inbox'"
    :items="inbox"
    :dates="due"
    @open="open"
    @origin="origin"
    @date="editor('date', $event)"
    @connect="configure('model')"
    @close="close"
  />
  <EntryEditor
    v-else-if="panel === 'date' || panel === 'document'"
    :kind="panel"
    :entry="entry"
    :task="entryTask"
    @close="close"
    @open="open($event, whole, !!current)"
  />
  <button
    v-if="ready && error && !selected && !panel"
    role="alert"
    class="error toast"
    @click="error = ''"
  >
    {{ error }} {{ tr('dismiss') }}
  </button>
</template>
