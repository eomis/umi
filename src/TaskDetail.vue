<script setup lang="ts">
import MarkdownText from './ui/MarkdownText.vue'
import DateField from './ui/DateField.vue'
import { tr, label, systemComment } from './i18n'
import { ref, computed, nextTick, onMounted, onBeforeUnmount, watch } from 'vue'
import {
  AtSign,
  Clock3,
  Bell,
  BellOff,
  Circle,
  CircleCheck,
  ArrowUpRight,
  ListChecks,
  ArrowLeft,
  Maximize2,
  Minimize2,
  X,
  Pin,
  PinOff,
  Ellipsis,
  Reply,
  Search,
  Paperclip,
  ListTree,
  Plus,
  ChevronDown,
  MessageCircle,
  CalendarDays,
  FileText,
  CornerUpLeft,
  CornerDownRight,
  Pencil,
  Archive,
  History,
  Wrench,
  FolderDown,
  RotateCcw,
} from '@lucide/vue'
import {
  states,
  jobStates,
  formatTime,
  taskNumber,
  displayDay,
  type Status,
  type Task,
  type CalendarEntry,
  type Material,
  type Action,
  type Comment,
} from './domain'
import { workspace } from './workspace'
import { availableSources, mentionedWorkers, sameConnection } from './providers'
import { saved, profile, example, workers, sources } from './prefs'
import UmiMark from './ui/UmiMark.vue'
import StatusMark from './ui/StatusMark.vue'
import SpaceLabel from './ui/SpaceLabel.vue'
import Dialog from './ui/Dialog.vue'
import TaskTools from './TaskTools.vue'
const props = defineProps<{ task: Task; target?: number; whole: boolean; canBack: boolean }>()
const emit = defineEmits<{
  close: []
  back: []
  zoom: []
  board: []
  open: [id: number]
  origin: [id: number]
  edit: [kind: 'date' | 'document', entry?: CalendarEntry | Material, task?: number]
  child: []
}>()
const {
  activity,
  job,
  tools,
  data,
  error,
  writing,
  change,
  source,
  respondComment,
  busy,
  disconnected,
} = workspace()
const dialog = ref<HTMLDialogElement>(),
  input = ref<HTMLTextAreaElement>(),
  timeline = ref<HTMLElement>(),
  panel = ref<'menu' | 'edit' | 'attach' | 'activity' | 'agents' | 'prop' | 'check' | 'tools'>()
function present() {
  const d = dialog.value
  if (!d) return
  if (d.open) d.close()
  if (props.whole) d.show()
  else d.showModal()
}
onMounted(present)
watch(() => props.whole, present, { flush: 'post' })
onBeforeUnmount(() => dialog.value?.close())
const scheduling = ref(false),
  when = ref('')
const timeError = tr('chooseAFutureTimeOrClearThe')
watch([when, scheduling], () => {
  if (error.value === timeError) error.value = ''
})
const scheduled = computed(
  () => new Map(data.value.jobs?.filter((j) => j.task === props.task.id).map((j) => [j.input, j])),
)
const draft = saved('draft.' + props.task.id, ''),
  quote = saved('quote.' + props.task.id, ''),
  query = ref(''),
  searching = ref(false),
  all = ref(false)
const filtered = computed(() =>
  data.value.comments.filter(
    (c) => c.task === props.task.id && c.body.toLowerCase().includes(query.value.toLowerCase()),
  ),
)
const posts = computed(() =>
  all.value || filtered.value.length <= 3 ? filtered.value : filtered.value.slice(-2),
)
watch(
  () => props.target,
  async (id) => {
    if (!id) return
    all.value = true
    query.value = ''
    await nextTick()
    timeline.value?.querySelector('[data-post="' + id + '"]')?.scrollIntoView({ block: 'center' })
  },
  { flush: 'post' },
)
const currentRun = computed(() => activity.forLane(props.task.id))
const waiting = computed(() => busy.value.includes(props.task.id))
const docs = computed(() => data.value.docs.filter((d) => d.task === props.task.id))
const dates = computed(() => data.value.dates.filter((d) => d.task === props.task.id))
const linked = computed(() =>
  data.value.tasks.filter((t) => t.parent === props.task.id || t.id === props.task.parent),
)
const title = ref(''),
  description = ref(''),
  space = ref<number | null>(null),
  revision = ref(0),
  comment = ref<Comment>()
const keyName = ref(''),
  oldKey = ref(''),
  fieldText = ref(''),
  checkIndex = ref(-1),
  confirmDelete = ref(false)
const checklist = computed(() => props.task.checklist ?? [])
const invalidKey = computed(
  () =>
    panel.value === 'prop' &&
    (!keyName.value.trim() ||
      ['空间', '状态', '更新于', tr('space'), tr('status'), tr('updated')].includes(
        keyName.value.trim(),
      ) ||
      (keyName.value.trim() !== oldKey.value &&
        Object.hasOwn(props.task.properties ?? {}, keyName.value.trim()))),
)
function editField(name = '', index?: number) {
  confirmDelete.value = false
  revision.value = props.task.revision
  keyName.value = name
  oldKey.value = name
  checkIndex.value = index ?? -1
  fieldText.value =
    (index == null ? props.task.properties?.[name] : checklist.value[index]?.text) ?? ''
  panel.value = index == null ? 'prop' : 'check'
}
function saveField(remove = false) {
  if (remove && !confirmDelete.value) {
    confirmDelete.value = true
    return
  }
  if (panel.value === 'prop') {
    const properties = { ...props.task.properties }
    if (oldKey.value) delete properties[oldKey.value]
    void update({
      revision: revision.value,
      properties: remove
        ? properties
        : { ...properties, [keyName.value.trim()]: fieldText.value.trim() },
    })
  } else {
    const list = [...checklist.value],
      index = checkIndex.value,
      text = fieldText.value.trim()
    if (remove) list.splice(index, 1)
    else if (index < 0) list.push({ text, done: false })
    else list[index] = { text, done: !!list[index]?.done }
    void update({ revision: revision.value, checklist: list })
  }
}
function toggleCheck(index: number) {
  void update({
    checklist: checklist.value.map((item, i) =>
      i === index ? { ...item, done: !item.done } : item,
    ),
  })
}
function edit() {
  title.value = props.task.title
  description.value = props.task.description
  space.value = props.task.space
  revision.value = props.task.revision
  panel.value = 'edit'
}
async function update(fields: Partial<Extract<Action, { kind: 'edit' }>>) {
  const { id, revision, title, status } = props.task
  const result = await change({ kind: 'edit', id, revision, title, status, ...fields })
  if (result === undefined) return
  if (fields.archived) emit('close')
  panel.value = undefined
}
function statusChanged(e: Event) {
  const control = e.target as HTMLSelectElement,
    status = control.value as Status
  control.value = props.task.status
  void update({ status })
}
function scrollEnd() {
  void nextTick(() => {
    if (timeline.value) timeline.value.scrollTop = timeline.value.scrollHeight
  })
}
function reply(text: string) {
  quote.value = text
  panel.value = undefined
  void nextTick(() => input.value?.focus())
}
const readyProviders = computed(() => availableSources(sources.value, tools.value))
const enabledAgents = computed(() =>
  workers.value.filter(
    (w) => w.enabled && readyProviders.value.some((p) => sameConnection(p, w.provider)),
  ),
)
const targets = computed(() => mentionedWorkers(draft.value, workers.value, readyProviders.value))
function mention(name: string) {
  draft.value = '@' + name + ' ' + draft.value
  panel.value = undefined
  void nextTick(() => input.value?.focus())
}
const proposal = ref<{ path: string; body: string; source: number }>()
function canSave(c: Comment) {
  const doc = output(c)
  return (
    !example &&
    !props.task.archived &&
    props.task.status !== 'done' &&
    !c.undone &&
    doc &&
    !doc.image &&
    doc.body.trim() &&
    new TextEncoder().encode(doc.body).length <= 32768
  )
}
function reviewFile(c: Comment) {
  const doc = output(c)
  if (!doc || !canSave(c)) return
  const path = /\.(md|txt|csv|json|log)$/.test(doc.title) ? doc.title : doc.title + '.md'
  proposal.value = { path, body: doc.body, source: c.id }
  panel.value = 'tools'
}
function output(c: Comment) {
  return c.run?.document
    ? docs.value.find((d) => d.id === c.run?.document)
    : example && c.id === 5 && c.task === 1
      ? docs.value.find((d) => d.id === 1)
      : undefined
}
async function submit() {
  const task = props.task,
    p = source.value
  if (!draft.value.trim() || waiting.value || disconnected.value) return
  const assigned = p && task.status !== 'done' ? targets.value : []
  if (assigned.length > 1) {
    error.value = tr('mentionOnlyOneAgentAtATime')
    return
  }
  const text = draft.value,
    quoted = quote.value
  const body =
    (quote.value ? '> ' + quote.value.replaceAll('\n', '\n> ') + '\n\n' : '') + draft.value.trim()
  if (body.length > 8000) {
    error.value = tr('commentsAndReferencesCannotExceed8000')
    return
  }
  const timed = scheduling.value
  let id: number | undefined
  if (timed) {
    const due = when.value ? Math.floor(new Date(when.value).getTime() / 1000) : null
    if (due !== null && (!Number.isFinite(due) || due * 1000 <= Date.now())) {
      error.value = timeError
      return
    }
    if (!p || task.status === 'done' || (!assigned.length && /(?:^|\s)@\S+/u.test(text))) {
      error.value = tr('checkTheAgentAndTaskStatus')
      return
    }
    if (
      !(await job({
        kind: 'submit',
        task: task.id,
        revision: task.revision,
        body,
        agent: assigned[0]?.name ?? '',
        due,
      }))
    )
      return
    scheduling.value = false
    when.value = ''
  } else {
    id = await change({ kind: 'comment', id: task.id, revision: task.revision, body })
    if (id === undefined) return
  }
  if (draft.value === text) draft.value = ''
  if (quote.value === quoted) quote.value = ''
  query.value = ''
  scrollEnd()
  if (p && id !== undefined) {
    await respondComment(task.id, id, p, assigned)
    scrollEnd()
  }
}
</script>
<template>
  <dialog
    data-detail
    ref="dialog"
    id="desk"
    class="detail"
    :class="whole ? 'whole' : 'windowed'"
    :aria-label="task.title"
    @cancel.prevent="emit('back')"
    @click.self="emit('close')"
  >
    <header class="taskhead line" data-tauri-drag-region>
      <button v-if="whole || canBack" class="icon" :aria-label="tr('back')" @click="emit('back')">
        <ArrowLeft />
      </button>
      <button class="quiet" @click="emit('board')">{{ tr('tasks') }}</button><span class="slash"
        >/</span
      ><SpaceLabel :id="task.space" /><span class="slash">/</span
      ><small>{{ taskNumber(task.id) }}</small
      ><span class="grow" />
      <small class="agent-progress" v-if="currentRun" role="status"
        ><UmiMark :motion="currentRun.motion" :size="28" alt="" />{{ currentRun.label }}</small
      >
      <button
        class="icon"
        :aria-label="task.pinned ? tr('unpin') : tr('pinTask')"
        :disabled="writing"
        @click="update({ pinned: !task.pinned })"
      >
        <component :is="task.pinned ? PinOff : Pin" :size="16" />
      </button>
      <button class="icon" :aria-label="tr('taskActions')" @click="panel = 'menu'">
        <Ellipsis />
      </button>
      <button
        class="icon zoom"
        :aria-label="whole ? tr('openInDialog') : tr('openFullPage')"
        @click="emit('zoom')"
      >
        <component :is="whole ? Minimize2 : Maximize2" :size="16" />
      </button>
      <button class="icon" v-if="!whole" :aria-label="tr('close')" @click="emit('close')">
        <X :size="19" />
      </button>
    </header>
    <div v-if="error" role="alert" class="error">{{ error }}</div>
    <div class="detailbody">
      <section class="center">
        <div class="leadsummary">
          <h1>{{ task.title }}</h1>
          <p v-if="task.description">{{ task.description }}</p>
          <button v-else class="quiet" @click="edit">{{ tr('addDescription') }}</button>
        </div>
        <div id="timeline" ref="timeline">
          <div class="feedtitle line">
            <b>{{ tr('comments') }}</b><small>{{ filtered.length }}</small
            ><span class="grow" />
            <button v-if="filtered.length > 3" class="quiet" @click="all = !all">
              {{
                all
                  ? tr('hideOlderComments')
                  : tr('show') + (filtered.length - 2) + tr('olderComments')
              }}
            </button>
            <button
              v-if="filtered.length || searching"
              class="icon"
              :aria-label="tr('findComments')"
              @click="
                () => {
                  searching = !searching
                  query = ''
                }
              "
            >
              <Search :size="15" />
            </button>
          </div>
          <input
            v-if="searching"
            v-model="query"
            type="search"
            :placeholder="tr('findComments')"
            autofocus
          />
          <article
            v-for="c in posts"
            :key="c.id"
            :data-post="c.id"
            :style="target === c.id ? { background: 'var(--tint)' } : undefined"
            class="post comment"
            :class="{ personal: c.role === 'user' }"
          >
            <div class="by line">
              <UmiMark v-if="c.role === 'assistant'" :size="32" />
              <b v-else>{{ profile === '我' ? tr('me') : profile }}</b>
              <time>{{ formatTime(c.created) }}</time><span class="grow" />
              <button
                v-if="!task.archived"
                class="icon"
                :aria-label="tr('quoteComment')"
                @click="reply(c.body)"
              >
                <Reply :size="15" />
              </button>
              <button
                class="icon"
                :aria-label="tr('commentDetails')"
                @click="
                  () => {
                    comment = c
                    panel = 'activity'
                  }
                "
              >
                <Ellipsis :size="16" />
              </button>
            </div>
            <div class="postbody">
              <MarkdownText v-if="c.role === 'assistant'" :text="systemComment(c)" />
              <p v-else>{{ systemComment(c) }}</p>
              <small class="line" v-if="scheduled.has(c.id)"
                ><Clock3 :size="13" />{{ scheduled.get(c.id)!.agent || 'umi' }} ·
                {{ formatTime(scheduled.get(c.id)!.due) }} ·
                {{
                  label(scheduled.get(c.id)!.reason) || jobStates[scheduled.get(c.id)!.state]
                }}</small
              >
              <div v-if="output(c)" class="task-attachment">
                <button class="linked-output" @click="emit('edit', 'document', output(c))">
                  <span class="thumb" :class="'t' + output(c)!.kind"><FileText :size="18" /></span
                  ><span class="grow"
                    ><b>{{ output(c)!.title }}</b
                    ><small>{{ tr('linkedFile') }} {{ label(output(c)!.kind) }}</small></span
                  ><ArrowUpRight :size="16" />
                </button>
                <button v-if="canSave(c)" class="btn save-draft" @click="reviewFile(c)">
                  <FolderDown :size="14" />{{ tr('saveToFolder') }}
                </button>
              </div>
              <small v-if="c.undone">{{ tr('taskUpdateUndone') }}</small>
              <div class="line" v-else-if="c.role === 'assistant'">
                <button
                  class="trace"
                  @click="
                    () => {
                      comment = c
                      panel = 'activity'
                    }
                  "
                >
                  <History :size="14" />{{ tr('viewRun') }}
                </button>
                <button
                  v-if="c.receipt && !c.run?.document"
                  class="trace"
                  :disabled="writing"
                  @click="change({ kind: 'undo', id: c.receipt })"
                >
                  <RotateCcw :size="14" />{{ tr('undoUpdate') }}
                </button>
              </div>
            </div>
          </article>
          <div v-if="!filtered.length" class="empty">
            {{ query ? tr('noMatchingComments') : tr('noCommentsYetAddSomeContextTo') }}
          </div>
        </div>
        <div class="inputarea" v-if="!task.archived">
          <div class="line commentHead">
            <b>{{ profile === '我' ? tr('me') : profile }}</b>
          </div>
          <form id="commentBox" @submit.prevent="submit">
            <div v-if="quote" class="line quoting">
              <Reply :size="14" /><span class="ell">{{ quote }}</span
              ><button
                type="button"
                class="icon"
                :aria-label="tr('removeReference')"
                @click="quote = ''"
              >
                <X :size="14" />
              </button>
            </div>
            <textarea
              id="comment"
              ref="input"
              v-model="draft"
              rows="2"
              maxlength="8000"
              :aria-label="tr('comments')"
              :placeholder="tr('addContextFeedbackOrARequest')"
              @keydown.enter="
                ($event: KeyboardEvent) => {
                  if (($event.metaKey || $event.ctrlKey) && !$event.isComposing) {
                    $event.preventDefault()
                    submit()
                  }
                }
              "
            />
            <div v-if="scheduling" class="job-time">
              <label
                >{{ tr('runTime')
                }}<DateField :aria-label="tr('runTime')" type="datetime-local" v-model="when"
              /></label>
              <small
                >{{ targets[0]?.name || 'umi' }} {{ when ? tr('scheduled') : tr('now')
                }}{{ tr('generateAFileKeepUmiRunning') }}</small
              >
            </div>
            <div class="line tools">
              <button
                v-if="!example && source && task.status !== 'done'"
                type="button"
                class="icon"
                :aria-pressed="scheduling"
                :aria-label="tr('scheduleRun')"
                :title="tr('scheduleRun')"
                @click="scheduling = !scheduling"
              >
                <Clock3 :size="16" />
              </button>
              <button
                type="button"
                class="icon"
                :aria-label="tr('attachFile')"
                @click="panel = 'attach'"
              >
                <Paperclip :size="16" />
              </button>
              <span class="grow" />
              <button
                v-if="source && task.status !== 'done' && enabledAgents.length"
                type="button"
                class="ghost"
                :aria-label="tr('delegateToAgent')"
                @click="panel = 'agents'"
              >
                <AtSign :size="15" />Agent
              </button>
              <small v-if="disconnected">{{ tr('reconnectTheChatProvider') }}</small>
              <small v-else-if="source && task.status !== 'done' && targets.length">{{
                targets.length === 1 ? tr('delegateTo') + targets[0]?.name : tr('chooseOneAgent')
              }}</small>
              <button
                type="submit"
                class="primary submitPost"
                :disabled="writing || waiting || disconnected || !draft.trim()"
              >
                {{ scheduling ? (when ? tr('schedule') : tr('runNow')) : tr('post') }}
              </button>
            </div>
          </form>
        </div>
        <div class="inputarea" v-else>
          <button class="btn" @click="update({ archived: false })">{{ tr('restoreTask') }}</button>
        </div>
      </section>
      <aside class="facts">
        <div class="ctx">
          <section class="fact">
            <div class="line factHead">
              <h4 class="grow">{{ tr('properties') }}</h4>
              <button
                v-if="!task.archived"
                class="icon"
                :title="tr('addProperty')"
                :aria-label="tr('addProperty')"
                @click="editField()"
              >
                <Plus :size="16" />
              </button>
            </div>
            <div class="prop">
              <span>{{ tr('status') }}</span>
              <div class="val status-control">
                <StatusMark :status="task.status" /><ChevronDown :size="14" />
                <select
                  :value="task.status"
                  :aria-label="tr('taskStatus')"
                  :disabled="writing"
                  @change="statusChanged"
                >
                  <option v-for="(s, k) in states" :key="k" :value="k">{{ s }}</option>
                </select>
              </div>
            </div>
            <div class="prop">
              <span>{{ tr('space') }}</span><button class="val" @click="edit">
                <SpaceLabel :id="task.space" />
              </button>
            </div>
            <div class="prop" v-for="(value, key) in task.properties" :key="key">
              <span>{{
                ['下一步', '完成条件', '内测批次', '集合点', '最晚返回', '失败环节'].includes(key)
                  ? label(key)
                  : key
              }}</span>
              <button class="val" @click="editField(key)">{{ value }}</button>
            </div>
            <div v-if="!Object.keys(task.properties ?? {}).length" class="prop">
              <span>{{ tr('updated') }}</span>
              <div class="val">{{ formatTime(task.updated) }}</div>
            </div>
          </section>
          <section class="fact" v-if="task.source">
            <div class="line factHead">
              <h4>{{ tr('connection') }}</h4>
            </div>
            <button class="refline origin" @click="emit('origin', task.source)">
              <MessageCircle :size="15" /><span class="ell">{{
                data.messages.find((m) => m.id === task.source)?.body || tr('viewOriginal')
              }}</span>
            </button>
          </section>
          <section class="fact" v-if="linked.length">
            <div class="line factHead">
              <h4 class="grow">{{ tr('linkTask') }}</h4>
              <button
                v-if="!task.archived"
                class="icon"
                :title="tr('addSubtask')"
                :aria-label="tr('addSubtask')"
                @click="emit('child')"
              >
                <Plus :size="14" />
              </button>
            </div>
            <button v-for="t in linked" :key="t.id" class="refline" @click="emit('open', t.id)">
              <component
                :is="task.parent === t.id ? CornerUpLeft : CornerDownRight"
                :size="15"
              /><span class="ell">{{ t.title }}</span
              ><small>{{ task.parent === t.id ? tr('parentAlt') : states[t.status] }}</small>
            </button>
          </section>
          <section class="fact" v-if="dates.length">
            <div class="line factHead">
              <h4 class="grow">{{ tr('calendar') }}</h4>
              <button
                v-if="!task.archived"
                class="icon"
                :title="tr('addEventAlt')"
                :aria-label="tr('addEventAlt')"
                @click="emit('edit', 'date', undefined, task.id)"
              >
                <Plus :size="14" />
              </button>
            </div>
            <button v-for="d in dates" :key="d.id" class="refline" @click="emit('edit', 'date', d)">
              <CalendarDays :size="15" /><span class="ell"
                >{{ displayDay(d.day) }} {{ d.time }} · {{ d.title }}</span
              >
            </button>
          </section>
          <section class="fact" v-if="docs.length">
            <div class="line factHead">
              <h4 class="grow">{{ tr('library') }}</h4>
              <small>{{ docs.length }}</small>
              <button
                v-if="!task.archived"
                class="icon"
                :title="tr('addFile')"
                :aria-label="tr('addFile')"
                @click="emit('edit', 'document', undefined, task.id)"
              >
                <Plus :size="14" />
              </button>
            </div>
            <button
              v-for="d in docs"
              :key="d.id"
              class="refline"
              @click="emit('edit', 'document', d)"
            >
              <FileText :size="15" /><span class="ell">{{ d.title }}</span>
            </button>
          </section>
          <section v-if="checklist.length" class="fact">
            <div class="line factHead">
              <h4 class="grow">{{ tr('checklist') }}</h4>
              <small>{{ checklist.filter((x) => x.done).length }} / {{ checklist.length }}</small>
              <button
                v-if="!task.archived"
                class="icon"
                :title="tr('addChecklistItem')"
                :aria-label="tr('addChecklistItem')"
                @click="editField('', -1)"
              >
                <Plus :size="14" />
              </button>
            </div>
            <div class="line criterion" v-for="(item, index) in checklist" :key="index">
              <button
                role="checkbox"
                :aria-checked="item.done"
                class="metaBtn grow"
                :class="{ ok: item.done }"
                :disabled="writing"
                @click="toggleCheck(index)"
              >
                <component class="i" :is="item.done ? CircleCheck : Circle" :size="15" /><span>{{
                  item.text
                }}</span>
              </button>
              <button class="icon" :aria-label="tr('editChecklist')" @click="editField('', index)">
                <Pencil :size="13" />
              </button>
            </div>
          </section>
          <section
            class="fact insert-links"
            v-if="
              !task.archived &&
              (!linked.length || !checklist.length || !dates.length || !docs.length)
            "
          >
            <button class="quiet" v-if="!checklist.length" @click="editField('', -1)">
              <ListChecks :size="15" />{{ tr('addChecklistItem') }}
            </button>
            <button class="quiet" v-if="!linked.length" @click="emit('child')">
              <ListTree :size="15" />{{ tr('addSubtask') }}
            </button>
            <button
              class="quiet"
              v-if="!dates.length"
              @click="emit('edit', 'date', undefined, task.id)"
            >
              <CalendarDays :size="15" />{{ tr('addEventAlt') }}
            </button>
            <button
              class="quiet"
              v-if="!docs.length"
              @click="emit('edit', 'document', undefined, task.id)"
            >
              <FileText :size="15" />{{ tr('addFile') }}
            </button>
          </section>
        </div>
      </aside>
    </div>
  </dialog>
  <TaskTools
    v-if="panel === 'tools'"
    :key="task.id"
    :task="task"
    :proposal="proposal"
    @close="
      () => {
        panel = undefined
        proposal = undefined
      }
    "
  />
  <Dialog v-if="panel === 'agents'" :title="tr('delegateToAgent')" @close="panel = undefined"
    ><div class="dbody">
      <p>{{ tr('postingSharesThisTaskSContextWith') }}</p>
      <button class="row" v-for="w in enabledAgents" :key="w.name" @click="mention(w.name)">
        @{{ w.name }}<small class="ell">{{ w.prompt }}</small>
      </button>
    </div></Dialog
  >
  <Dialog
    v-else-if="panel === 'menu'"
    :title="tr('taskActions')"
    :error="error"
    @close="panel = undefined"
    ><div class="dbody">
      <button class="row" @click="edit"><Pencil />{{ tr('editTask') }}</button>
      <button
        v-if="!example"
        class="row"
        @click="
          () => {
            proposal = undefined
            panel = 'tools'
          }
        "
      >
        <Wrench />{{ tr('taskTools') }}
      </button>
      <button
        v-if="!task.archived"
        class="row"
        :disabled="writing"
        :aria-label="task.followupPaused ? tr('resumeFollowups') : tr('pauseFollowups')"
        aria-describedby="followup-state"
        @click="
          change({
            kind: 'followup',
            id: task.id,
            revision: task.revision,
            paused: !task.followupPaused,
          })
        "
      >
        <component :is="task.followupPaused ? Bell : BellOff" aria-hidden="true" />
        {{ task.followupPaused ? tr('resumeFollowups') : tr('pauseFollowups') }}
        <small class="grow" id="followup-state" role="status">{{
          task.followupPaused ? tr('followupsPaused') : tr('followupsActive')
        }}</small>
      </button>
      <button class="row" @click="update({ archived: !task.archived })">
        <Archive />{{ task.archived ? tr('restoreTask') : tr('archiveTask') }}
      </button>
    </div></Dialog
  >
  <Dialog
    v-else-if="panel === 'prop' || panel === 'check'"
    :title="
      panel === 'prop'
        ? oldKey
          ? tr('editProperty')
          : tr('addProperty')
        : checkIndex < 0
          ? tr('addChecklistItem')
          : tr('editChecklistItem')
    "
    :error="error"
    @close="panel = undefined"
  >
    <form @submit.prevent="saveField()">
      <div class="dbody">
        <label v-if="panel === 'prop'"
          >{{ tr('propertyName')
          }}<input
            autofocus
            v-model="keyName"
            required
            maxlength="40"
            :placeholder="tr('nextStepAcceptanceCriteriaOwner')"
        /></label>
        <small class="danger" v-if="invalidKey && keyName.trim()">{{
          tr('chooseAUniquePropertyName')
        }}</small>
        <label
          >{{ panel === 'prop' ? tr('propertyValue') : tr('checklistItem')
          }}<input :autofocus="panel === 'check'" v-model="fieldText" required maxlength="180"
        /></label>
      </div>
      <footer class="dfoot">
        <button
          v-if="oldKey || checkIndex >= 0"
          class="danger ghost"
          type="button"
          :disabled="writing"
          @click="saveField(true)"
        >
          {{ confirmDelete ? tr('confirmDeletion') : tr('delete') }}
        </button>
        <span class="grow" /><button
          type="button"
          class="btn"
          :disabled="writing"
          @click="panel = undefined"
        >
          {{ tr('cancel') }}</button
        ><button
          class="primary"
          type="submit"
          :disabled="writing || invalidKey || !fieldText.trim()"
        >
          {{ tr('save') }}
        </button>
      </footer>
    </form></Dialog
  >
  <Dialog
    v-else-if="panel === 'edit'"
    :title="tr('editTask')"
    :error="error"
    @close="panel = undefined"
    ><form
      @submit.prevent="
        update({
          revision,
          title: title.trim(),
          description: description.trim(),
          space: space ?? 0,
        })
      "
    >
      <div class="dbody">
        <label
          >{{ tr('taskTitle') }}<input v-model="title" required autofocus maxlength="180"
        /></label>
        <label
          >{{ tr('description') }}<textarea v-model="description" rows="4" maxlength="8000" />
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
        <button type="button" class="btn" :disabled="writing" @click="panel = undefined">
          {{ tr('cancel') }}</button><button
          type="submit"
          class="primary"
          :disabled="writing || !title.trim()"
        >
          {{ tr('save') }}
        </button>
      </footer>
    </form></Dialog
  >
  <Dialog v-else-if="panel === 'attach'" :title="tr('attachFile')" @close="panel = undefined"
    ><div class="dbody">
      <small>{{ tr('attachingAFileIncludesItsFullText') }}</small>
      <button
        v-for="d in data.docs.filter((d) => !d.image)"
        :key="d.id"
        class="row"
        @click="reply('《' + d.title + '》\n' + d.body)"
      >
        {{ d.title }}
      </button>
      <div v-if="!data.docs.some((d) => !d.image)" class="empty">{{ tr('noFilesYet') }}</div>
    </div></Dialog
  >
  <Dialog
    v-else-if="panel === 'activity' && comment"
    :title="tr('commentDetails')"
    @close="panel = undefined"
    ><div class="dbody">
      <small
        >{{ comment.role === 'assistant' ? 'umi' : profile === '我' ? tr('me') : profile }} ·
        {{ formatTime(comment.created) }}</small
      >
      <template v-if="comment.run"
        ><h4>{{ tr('runDetails') }}</h4>
        <div class="prop">
          <span>{{ tr('connection') }}</span>
          <div class="val">{{ comment.run.source }}</div>
        </div>
        <div class="prop">
          <span>{{ tr('duration') }}</span>
          <div class="val">{{ comment.run.elapsed }} {{ tr('ms') }}</div>
        </div>
        <div class="prop">
          <span>{{ tr('action') }}</span>
          <div class="val">{{ label(comment.run.outcome) }}</div>
        </div>
        <h4>{{ tr('sourceComment') }}</h4>
        <p class="paper">
          {{
            data.comments.find((c) => c.id === comment?.run?.input)?.body ||
            tr('originalCommentUnavailable')
          }}
        </p>
        <h4>{{ tr('result') }}</h4></template
      >
      <MarkdownText
        v-if="comment.role === 'assistant'"
        class="paper"
        :text="systemComment(comment)"
      />
      <p v-else class="paper">{{ systemComment(comment) }}</p>
      <small v-if="comment.role === 'assistant'">{{
        comment.undone
          ? tr('updateUndone')
          : comment.receipt
            ? tr('taskUpdatedReceipt') + comment.receipt
            : tr('repliedOnThisTask')
      }}</small>
    </div></Dialog
  >
</template>

<style scoped>
.insert-links {
  display: grid;
  gap: 3px;
}
.insert-links .quiet {
  justify-content: flex-start;
  gap: 9px;
  min-height: 31px;
  color: var(--secondary);
  font-size: 13px;
  padding: 0 5px;
  border-radius: 8px;
}
.insert-links .quiet:hover {
  background: var(--hover);
  color: var(--ink);
}
</style>
