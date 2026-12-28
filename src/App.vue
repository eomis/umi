<script setup lang="ts">
import { tr } from './i18n'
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
  MessageCircle,
  Pin,
  Settings,
  Archive,
  ChevronRight,
} from '@lucide/vue'
import { useWorkspace } from './workspace'
import {
  itemTitle,
  states,
  type Status,
  type Message,
  type Task,
  type SettingsPage,
  type Material,
  type CalendarEntry,
} from './domain'
import StatusMark from './ui/StatusMark.vue'
import Dialog from './ui/Dialog.vue'
import Attention from './Attention.vue'
import { dueEntries, reminderTarget } from './attention'
import DesktopSettings from './DesktopSettings.vue'
import { useDesktop } from './useDesktop'
import UmiWordmark from './ui/UmiWordmark.vue'
import UmiMark from './ui/UmiMark.vue'
import Chat from './Chat.vue'
import ChatViewer from './ChatViewer.vue'
import { useViewer } from './viewer'
import Input from './ui/Input.vue'
import NavResize from './ui/NavResize.vue'
import { usePanes, railMin, viewerMin, chatMin } from './ui/panes'
import Board from './Board.vue'
import TaskDetail from './TaskDetail.vue'
import SearchPanel from './Search.vue'
import Library from './Library.vue'
import { checkUpdates, hasUpdate } from './updates'
import Connections from './Connections.vue'
import EntryEditor from './EntryEditor.vue'
import { saved, example, showExample } from './prefs'
const { data, error, ready, load, scan, change, writing, disconnected, reviewDue, activity } =
  useWorkspace()
const nav = computed(
  () =>
    [
      ['chat', MessageCircle, tr('chat')],
      ['tasks', PanelsTopLeft, tr('tasks')],
      ['agenda', CalendarDays, tr('calendar')],
      ['files', FolderClosed, tr('library')],
    ] as const,
)
const config = computed(
  () =>
    [
      ['model', Cable, tr('connections')],
      ['agent', Boxes, 'Agents'],
      ['memory', Fingerprint, tr('memory')],
      ['auth', ShieldCheck, tr('profileAccess')],
      ['general', Laptop, tr('general')],
      ['archive', Archive, tr('archivedTasks')],
    ] as const,
)
type Screen = (typeof nav.value)[number][0]
const screen = ref<Screen>('chat'),
  settings = ref<SettingsPage | 'general' | 'archive'>()
const createStatus = ref<Status>('mine')
const panel = ref<'create' | 'search' | 'date' | 'document' | 'inbox'>(),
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
const { controls, initialized } = useDesktop(data, ready, now, (event) => {
  if (event.kind === 'compose') {
    go('chat')
    void nextTick(() => chat.value?.compose())
    return
  }
  const target = reminderTarget(data.value, event.id, event.due)
  if (target.kind === 'task') open(target.id)
  else if (target.kind === 'date') {
    go('agenda')
    editor('date', target.date)
  } else panel.value = 'inbox'
})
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
    pending.value.filter((r) => r.state !== 'running').length +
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
const foreground = computed(() => (current.value ? undefined : activity.overall.value))
const mainTitle = computed(() =>
  settings.value
    ? tr('settings')
    : showingChat.value
      ? 'umi'
      : nav.value.find((n) => n[0] === screen.value)?.[2],
)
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
const viewer = useViewer()
const viewing = viewer.current
const reading = computed(() => !!viewing.value && showingChat.value && !whole.value)
const { widths, preferredRail, preferredViewer } = usePanes(reading)
watch([widths, reading], () => chat.value?.preserveReadingPosition())
function viewTask(id: number) {
  viewer.visit({ kind: 'task', id })
}
watch(viewing, (target) => {
  if (target?.kind !== 'task') return
  const id = target.id
  recent.value = [id, ...recent.value.filter((n) => n !== id)].slice(0, 30)
  seen.value[id] = data.value.comments.filter((c) => c.task === id).at(-1)?.id || 0
})
function go(s: Screen) {
  viewer.close()
  leave()
  settings.value = undefined
  screen.value = s
}
function configure(k: SettingsPage | 'general' | 'archive') {
  viewer.close()
  if (k === 'model' && !example) void scan()
  leave()
  settings.value = k
}
function open(id: number, full = false, related = false) {
  commentTarget.value = undefined
  close()
  if (related && current.value) trail.value.push(current.value)
  else trail.value = []
  current.value = id
  whole.value = full
  if (settings.value !== 'archive') settings.value = undefined
  recent.value = [id, ...recent.value.filter((n) => n !== id)].slice(0, 30)
}
watch([current, () => data.value.comments], () => {
  if (current.value)
    seen.value[current.value] =
      data.value.comments.filter((c) => c.task === current.value).at(-1)?.id || 0
})
function createFrom(
  m?: Message,
  scope: number | null = null,
  root?: Task,
  status: Status = 'mine',
) {
  createStatus.value = status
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
    status: createStatus.value,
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
const commentTarget = ref<number>()
function jump(id: number, comment?: number) {
  open(id)
  if (comment)
    void nextTick(() => {
      if (current.value === id) commentTarget.value = comment
    })
}
function search() {
  panel.value = 'search'
}
function editor(
  kind: 'date' | 'document',
  item?: Material | CalendarEntry,
  task: number | null = null,
) {
  if (panel.value === 'search') leave()
  entry.value = item
  entryTask.value = task
  panel.value = kind
}
function origin(id: number) {
  go('chat')
  void nextTick(() => chat.value?.origin(id))
}
function keyboard(e: KeyboardEvent) {
  if (e.defaultPrevented || e.isComposing || !ready.value) return
  const shortcut = (e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k'
  if (document.querySelector(shortcut ? 'dialog[open]:not([data-detail])' : 'dialog[open]')) return
  if (e.key === 'Escape' && current.value) {
    back()
    return
  }
  if (e.key === 'Escape' && viewing.value && !panel.value) {
    viewer.close()
    return
  }
  if (!e.ctrlKey && !e.metaKey) return
  if (shortcut) {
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
    // Send the initial reminder plan before a local check-in can acknowledge dates.
    void initialized.then(clockTick)
    await scan()
  }
}
onMounted(() => {
  void start()
  void checkUpdates(true)
  window.addEventListener('keydown', keyboard)
})
onUnmounted(() => window.removeEventListener('keydown', keyboard))
</script>
<template>
  <aside
    id="nav"
    :class="{ configuration: settings }"
    :style="
      settings
        ? undefined
        : { width: widths.rail + 'px', minWidth: railMin + 'px', flexShrink: reading ? 1 : 0 }
    "
  >
    <div class="brand" data-tauri-drag-region>
      <template v-if="!settings">
        <UmiWordmark />
        <button
          class="icon"
          :aria-label="mac ? tr('searchK') : tr('searchCtrlK')"
          :title="mac ? tr('searchK') : tr('searchCtrlK')"
          @click="search"
        >
          <Search :size="18" />
        </button>
      </template>
    </div>
    <template v-if="settings">
      <button class="return-home" :aria-label="tr('backToUmi')" @click="settings = undefined">
        <ArrowLeft :size="16" />{{ tr('backToUmi') }}
      </button>
      <template v-for="[k, icon, label] in config" :key="k">
        <button
          class="nav"
          :aria-current="settings === k ? 'page' : undefined"
          :title="k === 'general' && hasUpdate ? tr('updateAvailable') : undefined"
          :class="{ active: settings === k }"
          @click="settings = k"
        >
          <component :is="icon" class="i" :size="18" />{{ label }}
          <span v-if="k === 'general' && hasUpdate" class="update-dot" />
        </button>
      </template>
      <div class="settings-bottom">
        <button v-if="!example" class="nav" @click="showExample">
          <Laptop class="i" :size="17" />{{ tr('viewDemo') }}
        </button>
      </div>
    </template>
    <template v-else>
      <template v-for="[k, icon, label] in nav" :key="k">
        <button
          :data-nav="k"
          :aria-label="label"
          :aria-current="(whole ? 'tasks' : screen) === k ? 'page' : undefined"
          class="nav"
          :class="{ active: (whole ? 'tasks' : screen) === k }"
          @click="go(k)"
        >
          <component :is="icon" class="i" :size="18" /><span>{{ label }}</span
          ><span v-if="k === 'tasks' && mine.length" class="count">{{ mine.length }}</span>
        </button>
      </template>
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
      <div class="profile">
        <button
          class="nav"
          :aria-label="tr('settings')"
          :title="tr(hasUpdate ? 'updateAvailable' : 'settings')"
          @click="configure(hasUpdate ? 'general' : 'model')"
        >
          <Settings class="i" :size="19" /><b>{{ tr('settings') }}</b>
          <span v-if="hasUpdate" class="update-dot" />
        </button>
      </div>
    </template>
  </aside>
  <NavResize
    v-if="!settings"
    side="nav"
    :width="widths.rail"
    :minimum="railMin"
    :maximum="widths.railMax"
    @resize="preferredRail = $event"
  />
  <div
    v-show="!whole"
    class="main"
    :class="{ reading }"
    :style="reading ? { minWidth: chatMin + 'px' } : undefined"
    id="workspace"
  >
    <header id="top" data-tauri-drag-region>
      <button
        v-if="showingChat"
        class="chat-identity alert-button"
        :title="tr('umiPanel')"
        :aria-label="tr('umiPanel')"
        :aria-description="count ? count + tr('updatesAlt') : tr('noUpdates')"
        aria-haspopup="dialog"
        :aria-expanded="panel === 'inbox'"
        @click="panel = 'inbox'"
      >
        <UmiMark
          :motion="foreground?.motion ?? (chat?.composing ? 'listening' : 'idle')"
          interactive
          :size="38"
          :alt="tr('umi')"
        />
        <small v-if="foreground && foreground.lane" class="agent-progress" role="status"
          >{{ tr('task') }} {{ foreground.label }}</small
        >
        <span v-if="count" class="alert-count">{{ count > 99 ? '99+' : count }}</span>
      </button>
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
        <DesktopSettings v-if="settings === 'general'" :controls="controls" />
        <Board v-else-if="settings === 'archive'" archived :unread="unread" @open="open" />
        <Connections
          v-else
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
        @open="viewTask"
        @read="viewer.visit($event)"
        @web="viewer.visit({ kind: 'web', url: $event })"
        @create="createFrom"
        @board="go('tasks')"
        @agenda="go('agenda')"
        @date="editor('date', $event)"
        @document="viewer.visit({ kind: 'document', id: $event.id })"
      />
      <main v-else-if="screen === 'tasks'">
        <Board
          :unread="unread"
          @open="open"
          @create="(space, status) => createFrom(undefined, space, undefined, status)"
        />
      </main>
      <main v-else :key="screen"><Library :page="screen" @edit="editor" @open="open" /></main>
    </template>
  </div>
  <NavResize
    v-if="reading"
    side="viewer"
    :minimum="viewerMin"
    :maximum="widths.viewerMax"
    :width="widths.viewer"
    @resize="preferredViewer = $event"
  />
  <ChatViewer
    :style="{ flexBasis: widths.viewer + 'px', minWidth: viewerMin + 'px' }"
    v-if="viewing && showingChat"
    v-show="!whole"
    :target="viewing"
    :can-back="viewer.canBack.value"
    :can-forward="viewer.canForward.value"
    @visit="viewer.visit"
    @back="viewer.move(-1)"
    @forward="viewer.move(1)"
    @close="viewer.close"
    @expand="open($event)"
    @document="editor('document', $event)"
  />
  <TaskDetail
    v-if="selected"
    :key="selected.id"
    :task="selected"
    :target="commentTarget"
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
          }}<Input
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
        <label v-if="!candidate && !parent"
          >{{ tr('taskStatus')
          }}<select v-model="createStatus">
            <option v-for="(text, key) in states" :key="key" :value="key">{{ text }}</option>
          </select></label
        >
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
  <SearchPanel
    v-else-if="panel === 'search'"
    :recent="recentTasks"
    @close="close"
    @open="jump"
    @origin="origin"
    @edit="editor"
  />
  <Attention
    v-else-if="panel === 'inbox'"
    :chat="showingChat"
    :items="inbox"
    :dates="due"
    @preview="
      (id) => {
        close()
        viewTask(id)
      }
    "
    @open="open"
    @origin="origin"
    @date="editor('date', $event)"
    @connect="configure('model')"
    @configure="configure"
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
