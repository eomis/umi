<script setup lang="ts">
import { tr, shortDay, weekday, systemReply } from './i18n'
import { computed, ref, nextTick, onMounted, onBeforeUnmount, watch } from 'vue'
import {
  ChevronRight,
  ChevronUp,
  CircleDot,
  AtSign,
  Paperclip,
  ArrowUp,
  RotateCcw,
  Copy,
  Check,
  Reply,
  PencilLine,
  ListPlus,
  Link2,
  X,
  Activity,
  PanelsTopLeft,
  CalendarDays,
} from '@lucide/vue'
import { workspace } from './workspace'
import {
  states,
  dayKey,
  type Task,
  type Message,
  type Material,
  type CalendarEntry,
} from './domain'
import { saved, example, showExample } from './prefs'
import UmiMark from './ui/UmiMark.vue'
import Dialog from './ui/Dialog.vue'
import StatusMark from './ui/StatusMark.vue'
const { data, source, ask, change, disconnected, writing, thinking, error, activity } = workspace()
const props = defineProps<{ mine: Task[] }>()
const emit = defineEmits<{
  create: [message: Message]
  open: [id: number]
  board: []
  agenda: []
  date: [entry: CalendarEntry]
  document: [entry: Material]
}>()
const draft = saved('chat', ''),
  feed = ref<HTMLElement>(),
  input = ref<HTMLTextAreaElement>(),
  limit = ref(36),
  focus = ref(0),
  picker = ref<'task' | 'doc' | 'mine'>(),
  query = ref('')
const refTask = saved('thread', 0),
  refDoc = saved('paper', 0)
const current = computed(() => data.value.tasks.find((t) => t.id === refTask.value && !t.archived))
const attachment = computed(() => data.value.docs.find((d) => d.id === refDoc.value))
const visible = computed(() => data.value.messages.slice(-limit.value))
const links = computed(() => {
  const keys = new Map<number, Task>()
  for (const t of data.value.tasks) if (t.source) keys.set(t.source, t)
  for (const m of data.value.messages) {
    const task = data.value.tasks.find((t) => t.id === m.task)
    if (task) keys.set(m.id, task)
  }
  return keys
})
const linkedDate = (m: Message) => data.value.dates.find((d) => d.id === m.run?.date)
const linkedDoc = (m: Message) => data.value.docs.find((d) => d.id === m.run?.document)
const latest = computed(() => data.value.messages.at(-1))
const start = ref(dayKey(new Date()))
const timer = window.setInterval(() => {
  start.value = dayKey(new Date())
}, 60000)
onBeforeUnmount(() => window.clearInterval(timer))
const firstDate = (t: Task) =>
  data.value.dates
    .filter((d) => d.task === t.id && d.day >= start.value)
    .sort((a, b) => (a.day + a.time).localeCompare(b.day + b.time))[0]
const tasks = computed(() =>
  props.mine
    .map((t) => ({ t, date: firstDate(t) }))
    .sort(
      (a, b) =>
        (a.date?.day ?? 'z').localeCompare(b.date?.day ?? 'z') ||
        (a.date?.time ?? '').localeCompare(b.date?.time ?? ''),
    ),
)
const active = computed(() => data.value.tasks.filter((t) => !t.archived && t.status === 'active'))
const digest = computed(
  () =>
    latest.value?.role === 'assistant' &&
    !latest.value.task &&
    !!tasks.value.length &&
    (example || latest.value.run?.outcome === '待办概览'),
)
const clock = (s: number) => new Date(s * 1000).toTimeString().slice(0, 5)
function day(s?: number) {
  const d = s ? new Date(s * 1000) : new Date()
  return shortDay(d) + ' · ' + weekday(d)
}
function bottom() {
  void nextTick(() => {
    if (feed.value) feed.value.scrollTop = feed.value.scrollHeight
  })
}
function adjust() {
  if (!input.value) return
  input.value.style.height = 'auto'
  input.value.style.height = Math.min(150, input.value.scrollHeight) + 'px'
}
onMounted(() => {
  adjust()
  bottom()
  if (input.value) resize.observe(input.value)
})
let priorWidth = 0
const resize = new ResizeObserver(([item]) => {
  if (item && item.contentRect.width !== priorWidth) {
    priorWidth = item.contentRect.width
    adjust()
  }
})
onBeforeUnmount(() => resize.disconnect())
watch(draft, () => nextTick(adjust))
const quoteId = saved('quoteMessage', 0)
const quoted = computed(() => data.value.messages.find((m) => m.id === quoteId.value))
const pending = computed(() => activity.calls.get(0))
watch(pending, (next, old) => {
  if (next && !old) bottom()
})
const copied = ref(0)
let copyTimer: ReturnType<typeof setTimeout>
onBeforeUnmount(() => clearTimeout(copyTimer))
function parts(m: Message) {
  const match =
    m.role === 'user' && /\n\n引用资料《消息 #(\d+) · (UMI|我)》\n([\s\S]+)$/.exec(m.body)
  return match
    ? { body: m.body.slice(0, match.index), id: Number(match[1]), from: match[2], quote: match[3] }
    : { body: m.body, id: 0 }
}
function quote(m: Message) {
  quoteId.value = m.id
  input.value?.focus()
}
async function copy(m: Message) {
  try {
    await navigator.clipboard.writeText(parts(m).body)
    clearTimeout(copyTimer)
    copied.value = m.id
    copyTimer = setTimeout(() => (copied.value = 0), 1500)
  } catch {
    error.value = tr('copyFailedSelectTheTextAndCopy')
  }
}
function edit(m: Message) {
  const { body, id } = parts(m)
  if (draft.value.trim() || quoted.value || attachment.value || current.value) {
    error.value = tr('sendOrClearYourDraftBeforeEditing')
    input.value?.focus()
    return
  }
  draft.value = body
  refTask.value = m.task ?? 0
  quoteId.value = id
  void nextTick(() => {
    input.value?.focus()
    input.value?.setSelectionRange(body.length, body.length)
  })
}
function more() {
  const before = feed.value?.scrollHeight ?? 0
  limit.value += 36
  void nextTick(() => {
    if (feed.value) feed.value.scrollTop += feed.value.scrollHeight - before
  })
}
async function send() {
  const p = source.value,
    body = draft.value.trim()
  if (writing.value || thinking.value || !body || disconnected.value) return
  const doc = attachment.value
  const q = quoted.value
  const reference = q
    ? '\n\n引用资料《消息 #' +
      q.id +
      ' · ' +
      (q.role === 'user' ? '我' : 'UMI') +
      '》\n' +
      parts(q).body
    : ''
  const text = (doc ? `${body}\n\n引用资料《${doc.title}》\n${doc.body}` : body) + reference
  if (text.length > 8000) {
    error.value = tr('keepTheMessageAndReferencesUnder8')
    return
  }
  const id = await change({ kind: 'note', body: text, task: current.value?.id })
  if (!id) return
  if (draft.value.trim() === body) {
    draft.value = ''
    refTask.value = 0
    refDoc.value = 0
    quoteId.value = 0
  }
  bottom()
  input.value?.focus()
  if (p) {
    await ask(id, p)
    bottom()
  }
}
function choose(m: 'task' | 'doc' | 'mine') {
  query.value = ''
  picker.value = m
}
function attach(d: Material) {
  refDoc.value = d.id
  picker.value = undefined
}
function origin(id: number) {
  focus.value = id
  limit.value = Math.max(
    limit.value,
    data.value.messages.length - data.value.messages.findIndex((m) => m.id === id),
  )
  void nextTick(() => document.getElementById('message-' + id)?.scrollIntoView({ block: 'center' }))
}
defineExpose({ origin })
</script>
<template>
  <main id="main" ref="feed" :class="{ first: !visible.length && !mine.length }">
    <section class="conversation">
      <button v-if="data.messages.length > limit" class="older ghost" @click="more">
        {{ tr('loadOlderMessages') }}
      </button>
      <template v-if="!visible.length">
        <div v-if="mine.length" class="dayline">{{ day() }}</div>
        <article v-if="mine.length" class="msg">
          <UmiMark :size="32" />
          <div class="grow">
            <div class="author">
              {{ tr('needsMyInput') }}<time>{{ mine.length }} {{ tr('items') }}</time>
            </div>
            <div class="requests">
              <button
                v-for="{ t } in tasks.slice(0, 3)"
                :key="t.id"
                class="askLine"
                @click="emit('open', t.id)"
              >
                <CircleDot class="i" :size="16" /><span class="grow"
                  ><b>{{ t.properties?.下一步 || t.title }}</b
                  ><small>{{ t.properties?.下一步 ? t.title : t.description }}</small></span
                ><ChevronRight class="i" :size="15" />
              </button>
            </div>
          </div>
        </article>
        <h1 v-else class="intro"><UmiMark wordmark :size="62" /></h1>
      </template>
      <template v-for="(m, index) in visible" :key="m.id">
        <div class="dayline" v-if="!index || day(m.created) !== day(visible[index - 1]?.created)">
          {{ day(m.created) }}
        </div>
        <article
          :id="'message-' + m.id"
          class="message"
          :class="[m.role === 'user' ? 'me' : 'msg', { highlight: focus === m.id }]"
        >
          <div :class="{ grow: m.role === 'assistant' }">
            <button v-if="parts(m).id" class="quote-history" @click="origin(parts(m).id)">
              <Reply :size="13" /><b>{{ parts(m).from === 'UMI' ? 'UMI' : tr('me') }}</b
              ><span class="ell">{{ parts(m).quote }}</span>
            </button>
            <p :title="clock(m.created)">
              {{ m.role === 'assistant' && m.run ? systemReply(m.body) : parts(m).body }}
            </p>
            <small v-if="m.undone">{{ tr('undoneTheOriginalMessageIsStillHere') }}</small>
            <div v-else-if="links.has(m.id) || m.receipt || m.run?.date" class="line receipt">
              <button
                class="tasklink"
                v-if="links.has(m.id)"
                @click="emit('open', links.get(m.id)!.id)"
              >
                <StatusMark compact :status="links.get(m.id)!.status" /><span class="ell">{{
                  links.get(m.id)!.title
                }}</span
                ><small>{{ states[links.get(m.id)!.status] }}</small
                ><ChevronRight class="i" :size="13" />
              </button>
              <button v-if="linkedDoc(m)" class="quiet" @click="emit('document', linkedDoc(m)!)">
                {{ tr('viewFile') }}
              </button>
              <button v-if="linkedDate(m)" class="quiet" @click="emit('date', linkedDate(m)!)">
                <CalendarDays :size="14" />{{ tr('viewEvent') }}
              </button>
              <button
                v-if="m.receipt"
                class="quiet"
                :disabled="writing"
                @click="change({ kind: 'undo', id: m.receipt })"
              >
                <RotateCcw :size="13" />{{ tr('undo') }}
              </button>
            </div>
            <template v-if="digest && m === latest">
              <div class="requests">
                <button
                  class="askLine"
                  v-for="{ t, date } in tasks.slice(0, 3)"
                  :key="t.id"
                  @click="emit('open', t.id)"
                >
                  <CircleDot class="i" :size="16" /><span class="grow"
                    ><b>{{ t.properties?.下一步 || t.title }}</b
                    ><small>{{ t.properties?.下一步 ? t.title : t.description }}</small></span
                  ><span class="at" v-if="date" :class="{ today: date.day === start }"
                    >{{
                      date.day === start ? tr('today') : shortDay(new Date(date.day + 'T12:00'))
                    }}
                    {{ date.time }}{{ date.kind === '截止' ? tr('due') : '' }}</span
                  ><ChevronRight class="i" :size="15" />
                </button>
                <button v-if="tasks.length > 3" class="quiet" @click="choose('mine')">
                  {{ tr('viewAll') }} {{ tasks.length }} {{ tr('items') }}
                </button>
              </div>
              <button class="checkIn" @click="emit('board')">
                <Activity :size="16" />{{ active.length }} {{ tr('inProgress')
                }}<ChevronRight :size="14" />
              </button>
              <button
                v-if="data.dates.some((d) => d.day === start)"
                class="checkIn"
                @click="emit('agenda')"
              >
                <CalendarDays :size="16" />{{ tr('todaySEvents') }}<ChevronRight :size="14" />
              </button>
            </template>
            <div class="message-actions">
              <time>{{ clock(m.created) }}</time>
              <button
                class="icon"
                :title="tr('copy')"
                :aria-label="tr('copyMessage')"
                @click="copy(m)"
              >
                <Check v-if="copied === m.id" :size="14" /><Copy v-else :size="14" />
              </button>
              <button class="icon" :title="tr('quote')" :aria-label="tr('quote')" @click="quote(m)">
                <Reply :size="15" />
              </button>
              <button
                v-if="m.role === 'user'"
                class="icon"
                :title="tr('editAndResend')"
                :aria-label="tr('editAndResend')"
                @click="edit(m)"
              >
                <PencilLine :size="15" />
              </button>
              <button
                v-if="
                  m.role === 'user' && !links.has(m.id) && !m.undone && !m.receipt && !m.run?.date
                "
                class="icon"
                :aria-label="tr('createTaskFromMessage')"
                :title="tr('createTaskFromMessage')"
                @click="emit('create', m)"
              >
                <ListPlus :size="16" />
              </button>
              <button
                v-if="m === latest && m.role === 'user' && source && !thinking"
                class="icon"
                :aria-label="tr('askUmiToRespond')"
                :title="tr('askUmiToRespond')"
                :disabled="disconnected"
                @click="ask(m.id, source).then(bottom)"
              >
                <RotateCcw :size="14" />
              </button>
            </div>
          </div>
        </article>
      </template>
      <article v-if="pending" class="waiting-reply" role="status">
        <span><i></i><i></i><i></i></span>{{ pending.label }}
      </article>
    </section>
  </main>
  <footer id="composer">
    <div class="composer">
      <button class="pend" v-if="tasks.length && !digest" @click="choose('mine')">
        <CircleDot class="i" :size="15" />{{ tasks.length }} {{ tr('needMyInput')
        }}<ChevronUp :size="15" />
      </button>
      <form id="chatbox" @submit.prevent="send">
        <div class="line quote" v-if="quoted">
          <Reply :size="15" /><b>{{ quoted.role === 'user' ? tr('me') : 'UMI' }}</b
          ><span class="ell">{{ parts(quoted).body }}</span>
          <button
            type="button"
            class="icon"
            :aria-label="tr('removeQuotedMessage')"
            @click="quoteId = 0"
          >
            <X />
          </button>
        </div>
        <div class="line quote" v-if="current">
          <Link2 :size="15" /><span class="ell">{{ current.title }}</span
          ><button type="button" class="icon" :aria-label="tr('unlinkTask')" @click="refTask = 0">
            <X />
          </button>
        </div>
        <div class="line quote" v-if="attachment">
          <Paperclip :size="15" /><span class="ell"
            >{{ attachment.title }} {{ tr('fullTextIncluded') }}</span
          ><button
            type="button"
            class="icon"
            :aria-label="tr('removeReference')"
            @click="refDoc = 0"
          >
            <X />
          </button>
        </div>
        <div class="attach-actions line">
          <button
            type="button"
            class="icon"
            :aria-label="tr('attachFile')"
            :title="tr('attachFile')"
            @click="choose('doc')"
          >
            <Paperclip :size="18" />
          </button>
          <button
            type="button"
            class="icon"
            :aria-label="tr('linkTask')"
            :title="tr('linkTask')"
            @click="choose('task')"
          >
            <AtSign :size="18" />
          </button>
        </div>
        <textarea
          ref="input"
          id="chat"
          v-model="draft"
          rows="1"
          maxlength="8000"
          :aria-label="tr('messageInput')"
          :placeholder="
            current
              ? tr('continueWithThisTask')
              : source
                ? tr('messageUmi')
                : tr('captureAThoughtOrTask')
          "
          @keydown.enter.exact="
            ($event: KeyboardEvent) => {
              if (!$event.isComposing) {
                $event.preventDefault()
                send()
              }
            }
          "
        />
        <div class="tools line">
          <button
            class="send"
            :aria-label="tr('send')"
            :disabled="writing || thinking || disconnected || !draft.trim()"
          >
            <ArrowUp :size="19" />
          </button>
        </div>
      </form>
      <div class="launch-actions line" v-if="!visible.length && !mine.length && !example">
        <button @click="showExample"><PanelsTopLeft :size="15" />{{ tr('viewDemo') }}</button>
      </div>
    </div>
  </footer>
  <Dialog
    v-if="picker"
    :title="
      picker === 'mine' ? tr('needsMyInput') : picker === 'doc' ? tr('attachFile') : tr('linkTask')
    "
    @close="picker = undefined"
  >
    <div class="dbody">
      <input type="search" autofocus v-model="query" :placeholder="tr('search')" />
      <template v-if="picker === 'doc'"
        ><button
          v-for="d in data.docs.filter((d) => d.title.includes(query))"
          :key="d.id"
          class="row"
          @click="attach(d)"
        >
          {{ d.title }}
        </button>
        <div v-if="!data.docs.length" class="empty">{{ tr('noFilesYet') }}</div></template
      >
      <template v-else>
        <button
          v-for="t in (picker === 'mine' ? mine : data.tasks).filter(
            (t) => !t.archived && t.title.includes(query),
          )"
          :key="t.id"
          class="row"
          @click="
            () => {
              picker === 'mine' ? emit('open', t.id) : (refTask = t.id)
              picker = undefined
            }
          "
        >
          <StatusMark :status="t.status" /><span class="ell">{{ t.title }}</span>
        </button>
        <div v-if="!data.tasks.length" class="empty">{{ tr('noTasksYet') }}</div>
      </template>
    </div>
  </Dialog>
</template>
