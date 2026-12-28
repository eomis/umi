<script setup lang="ts">
import { mentionAt, textExcerpt } from './chatContext'
import Button from './ui/Button.vue'
import MessageQuote from './ui/MessageQuote.vue'
import AgentStatus from './ui/AgentStatus.vue'
import { desktop } from './native'
import AgentReply from './ui/AgentReply.vue'
import { tr, label, weekday } from './i18n'
import { computed, ref, nextTick, onMounted, onBeforeUnmount, watch } from 'vue'
import {
  ChevronRight,
  ChevronUp,
  CircleDot,
  Plus,
  FileText,
  Paperclip,
  FolderOpen,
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
import { linkMessages, reviewDay, reviewTasks, sameOverview } from './focus'
import ReviewCards from './ReviewCards.vue'
import { workspace } from './workspace'
import {
  states,
  dayKey,
  taskNumber,
  type Task,
  type Message,
  type Material,
  type CalendarEntry,
} from './domain'
import { saved, example, showExample, projectDraft as project } from './prefs'
import UmiWordmark from './ui/UmiWordmark.vue'
import LinkText from './ui/LinkText.vue'
import type { PreviewTarget } from './viewer'
import Dialog from './ui/Dialog.vue'
import StatusMark from './ui/StatusMark.vue'
const { data, load, source, ask, change, disconnected, writing, thinking, error, activity } =
  workspace()
const props = defineProps<{ mine: Task[] }>()
const emit = defineEmits<{
  create: [message: Message]
  open: [id: number]
  board: []
  agenda: []
  date: [entry: CalendarEntry]
  document: [entry: Material]
  read: [target: Extract<PreviewTarget, { kind: 'snapshot' | 'document' }>]
  web: [url: string]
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
const dismissedNote = saved('dismissedFirstNote', false)
const attachment = computed(() => data.value.docs.find((d) => !d.image && d.id === refDoc.value))
const visible = computed(() => data.value.messages.slice(-limit.value))
const links = computed(() => linkMessages(data.value.tasks, visible.value))
const linkedDate = (m: Message) => data.value.dates.find((d) => d.id === m.run?.date)
const linkedDoc = (m: Message) => data.value.docs.find((d) => d.id === m.run?.document)
const latest = computed(() => data.value.messages.at(-1))
const now = ref(new Date())
const start = computed(() => dayKey(now.value))
function syncClock() {
  now.value = new Date()
}
const timer = window.setInterval(syncClock, 60000)
window.addEventListener('focus', syncClock)
onBeforeUnmount(() => {
  window.clearInterval(timer)
  window.removeEventListener('focus', syncClock)
})
const tasks = computed(() => reviewTasks(props.mine, data.value.review?.order))
const digest = computed(() => latest.value?.run?.overview)
// Refresh the host order only at the next time boundary it supplied.
const expired = computed(() => {
  const until = data.value.review?.validThrough
  return !!until && start.value + 'T' + now.value.toTimeString().slice(0, 5) > until
})
watch(
  expired,
  (stale) => {
    if (stale && !example && !writing.value) void load()
  },
  { immediate: true },
)
const currentDigest = computed(() => {
  const saved = digest.value
  if (
    !saved ||
    !latest.value ||
    expired.value ||
    dayKey(new Date(latest.value.created * 1000)) !== start.value
  )
    return false
  return sameOverview(saved, data.value.review)
})
const clock = (s: number) => new Date(s * 1000).toTimeString().slice(0, 5)
function day(s?: number) {
  const d = s ? new Date(s * 1000) : new Date()
  return reviewDay(d, start.value) + ' · ' + weekday(d)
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
const incomplete = computed(() =>
  data.value.pending?.find(
    (r) =>
      !r.lane &&
      r.input === latest.value?.id &&
      (r.state === 'failed' || r.state === 'interrupted'),
  ),
)
const reviewing = ref<string>()
const selecting = ref(false)
const filePicker = ref<HTMLInputElement>()
const tray = ref<HTMLElement>()
const plus = ref(false)
const mention = ref<ReturnType<typeof mentionAt>>()
const active = ref(0)
const options = computed(() => {
  const query = mention.value?.query.toLowerCase() ?? ''
  return data.value.tasks
    .filter(
      (t) =>
        !t.archived &&
        (t.title.toLowerCase().includes(query) || taskNumber(t.id).toLowerCase().includes(query)),
    )
    .slice(0, 7)
})
function updateMention() {
  const el = input.value
  mention.value =
    el && el.selectionStart === el.selectionEnd ? mentionAt(el.value, el.selectionStart) : undefined
  active.value = 0
  plus.value = false
}
function dismissTray() {
  plus.value = false
  mention.value = undefined
}
function outside(e: Event) {
  if (!tray.value?.contains(e.target as Node) && e.target !== input.value) dismissTray()
}
onMounted(() => document.addEventListener('pointerdown', outside))
onBeforeUnmount(() => document.removeEventListener('pointerdown', outside))
function selectMention(t: Task) {
  const range = mention.value
  if (!range) return
  refTask.value = t.id
  draft.value = draft.value.slice(0, range.start) + draft.value.slice(range.end)
  dismissTray()
  void nextTick(() => {
    input.value?.focus()
    input.value?.setSelectionRange(range.start, range.start)
  })
}
function keydown(e: KeyboardEvent) {
  if (e.isComposing || e.keyCode === 229) return
  if (e.key === 'Escape' && (plus.value || mention.value)) {
    e.preventDefault()
    dismissTray()
    input.value?.focus()
    return
  }
  if (mention.value && e.key === 'Enter' && !options.value.length && !e.shiftKey) {
    e.preventDefault()
    dismissTray()
    return
  }
  if (
    mention.value &&
    options.value.length &&
    ['ArrowDown', 'ArrowUp', 'Enter', 'Tab'].includes(e.key) &&
    !e.shiftKey
  ) {
    e.preventDefault()
    if (e.key === 'Enter' || e.key === 'Tab') {
      selectMention(options.value[active.value] ?? options.value[0]!)
      return
    }
    active.value =
      (active.value + (e.key === 'ArrowDown' ? 1 : -1) + options.value.length) %
      options.value.length
    document.getElementById('mention-' + active.value)?.scrollIntoView({ block: 'nearest' })
  } else if (e.key === 'Enter' && !e.shiftKey && !e.ctrlKey && !e.altKey && !e.metaKey) {
    e.preventDefault()
    void send()
  }
}
async function collect(read: () => Promise<string | null>) {
  dismissTray()
  if (selecting.value) return
  selecting.value = true
  error.value = ''
  try {
    const text = await read()
    if (!text) return
    const assembled = [project.value, text].filter(Boolean).join('\n\n')
    if (assembled.length > 7000) {
      reviewing.value = assembled
    } else {
      project.value = assembled
      void nextTick(() => input.value?.focus())
    }
  } catch {
    error.value = tr('projectMissing')
  } finally {
    selecting.value = false
  }
}
async function addFiles() {
  const files = Array.from(filePicker.value?.files ?? [])
  if (!files.length) return
  if (filePicker.value) filePicker.value.value = ''
  await collect(async () => {
    if (files.length > 12) throw Error('files')
    return (await Promise.all(files.map(textExcerpt))).join('\n\n')
  })
}
function cancelReview() {
  reviewing.value = undefined
}
function attachProject() {
  project.value = reviewing.value?.trim() ?? ''
  cancelReview()
  void nextTick(() => input.value?.focus())
}

watch(pending, (next, old) => {
  if (next && !old) bottom()
})
const copied = ref(0)
let copyTimer: ReturnType<typeof setTimeout>
onBeforeUnmount(() => clearTimeout(copyTimer))
const messageTimes = computed(() => new Map(data.value.messages.map((m) => [m.id, m.created])))
function quoteTime(id: number) {
  const created = messageTimes.value.get(id)
  return created ? clock(created) : undefined
}
function parts(m: Message) {
  const match =
    m.role === 'user' && /\n\n引用资料《消息 #(\d+) · (umi|我)》\n([\s\S]+)$/i.exec(m.body)
  const raw = match ? m.body.slice(0, match.index) : m.body
  const projectRef =
    m.role === 'user' &&
    /\n\n引用资料《(?:项目摘录|Project excerpt|本地摘录|Local excerpt)》\n([\s\S]+)$/.exec(raw)
  return {
    body: projectRef ? raw.slice(0, projectRef.index) : raw,
    excerpt: projectRef ? projectRef[1]! : '',
    id: match ? Number(match[1]) : 0,
    from: match ? match[2] : undefined,
    quote: match ? match[3] : undefined,
  }
}
// A sent reference is immutable even if its library entry changes or disappears.
const sharedFiles = computed(() => {
  const snapshots = new Map<number, { title: string; body: string; prompt: string }>()
  for (const m of visible.value) {
    if (m.role !== 'user') continue
    const prompt = parts(m).body
    const file = /\n\n引用资料《([^\n》]+)》\n([\s\S]+)$/.exec(prompt)
    if (file)
      snapshots.set(m.id, { title: file[1]!, body: file[2]!, prompt: prompt.slice(0, file.index) })
  }
  return snapshots
})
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
  const { body, id, excerpt } = parts(m)
  if (draft.value.trim() || project.value || quoted.value || attachment.value || current.value) {
    error.value = tr('sendOrClearYourDraftBeforeEditing')
    input.value?.focus()
    return
  }
  draft.value = body
  project.value = excerpt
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
  if (writing.value || thinking.value || selecting.value || !body || disconnected.value) return
  dismissTray()
  const doc = attachment.value
  const q = quoted.value
  const reference = q
    ? '\n\n引用资料《消息 #' +
      q.id +
      ' · ' +
      (q.role === 'user' ? '我' : 'umi') +
      '》\n' +
      parts(q).body
    : ''
  const excerpt = project.value
  const appendix = excerpt ? '\n\n引用资料《' + tr('projectExcerpt') + '》\n' + excerpt : ''
  const text =
    (doc ? `${body}\n\n引用资料《${doc.title}》\n${doc.body}` : body) + appendix + reference
  if (text.length > 8000) {
    error.value = tr('keepTheMessageAndReferencesUnder8')
    return
  }
  const id = await change({ kind: 'note', body: text, task: current.value?.id })
  if (!id) return
  if (draft.value.trim() === body) {
    if (project.value === excerpt) project.value = ''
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
  dismissTray()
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
const composing = ref(false)
let endTyping = 0
function typed() {
  updateMention()
  clearTimeout(endTyping)
  composing.value = !!input.value?.value.trim()
  endTyping = window.setTimeout(() => {
    composing.value = false
  }, 1800)
}
onBeforeUnmount(() => clearTimeout(endTyping))
watch(draft, (v) => {
  if (!v) composing.value = false
})
// Hold the current message in place as opening the viewer reflows the conversation.
function preserveReadingPosition() {
  const el = feed.value
  if (!el) return
  if (el.scrollHeight - el.clientHeight - el.scrollTop < 3) {
    bottom()
    return
  }
  const top = el.getBoundingClientRect().top + 54
  const anchor = Array.from(el.querySelectorAll('.message')).find(
    (row) => row.getBoundingClientRect().bottom > top,
  )
  if (!anchor) return
  const before = anchor.getBoundingClientRect().top
  void nextTick(() => {
    if (anchor.isConnected) el.scrollTop += anchor.getBoundingClientRect().top - before
  })
}
defineExpose({ composing, origin, preserveReadingPosition, compose: () => input.value?.focus() })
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
          <div class="grow">
            <div class="author">
              {{ tr('needsMyInput') }}<time>{{ mine.length }} {{ tr('items') }}</time>
            </div>
            <ReviewCards
              v-if="data.review"
              :items="data.review.items"
              :today="start"
              @open="emit('open', $event)"
            />
          </div>
        </article>
        <div v-else>
          <h1 class="intro"><UmiWordmark /></h1>
          <p
            v-if="
              !dismissedNote &&
              !data.tasks.length &&
              !data.docs.length &&
              !data.dates.length &&
              !example
            "
            class="first-note"
          >
            {{ tr('firstNote') }}
            <button class="ghost" @click="dismissedNote = true">{{ tr('dismissNote') }}</button>
          </p>
        </div>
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
            <small
              v-if="m.run?.outcome === '待办概览' && (m !== latest || !currentDigest)"
              class="overview-history"
            >
              {{ tr('overviewHistory') }} · {{ clock(m.created) }}
            </small>
            <AgentReply
              v-if="m.role === 'assistant'"
              :message="m"
              :doc="linkedDoc(m)"
              @read="emit('read', $event)"
              @web="emit('web', $event)"
            />
            <div v-else :class="parts(m).id ? 'reply-bubble' : 'plain-bubble'">
              <MessageQuote
                v-if="parts(m).id"
                class="quote-history"
                :assistant="parts(m).from?.toLowerCase() === 'umi'"
                :time="quoteTime(parts(m).id)"
                :text="parts(m).quote ?? ''"
                @click="origin(parts(m).id)"
              />
              <p :title="clock(m.created)">
                <LinkText
                  :text="sharedFiles.get(m.id)?.prompt ?? parts(m).body"
                  @open="emit('web', $event)"
                />
              </p>
            </div>
            <button
              v-if="sharedFiles.has(m.id)"
              class="tasklink"
              @click="
                emit('read', {
                  kind: 'snapshot',
                  id: m.id,
                  title: sharedFiles.get(m.id)!.title,
                  body: sharedFiles.get(m.id)!.body,
                })
              "
            >
              <FileText :size="15" /><span class="ell">{{ sharedFiles.get(m.id)!.title }}</span
              ><ChevronRight :size="13" />
            </button>
            <details v-if="parts(m).excerpt" class="excerpt-history">
              <summary>{{ tr('projectExcerpt') }}</summary>
              <pre>{{ parts(m).excerpt }}</pre>
              <button
                class="quiet"
                @click="
                  emit('read', {
                    kind: 'snapshot',
                    id: -m.id,
                    title: tr('projectExcerpt'),
                    body: parts(m).excerpt,
                  })
                "
              >
                {{ tr('sideViewer') }}<ChevronRight :size="14" />
              </button>
            </details>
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
            <ReviewCards
              v-if="m.run?.overview"
              :items="m.run.overview.items"
              :today="start"
              :historical="m !== latest || !currentDigest"
              @open="emit('open', $event)"
            >
              <button
                v-if="m === latest && currentDigest && tasks.length > 3"
                class="quiet"
                @click="choose('mine')"
              >
                {{ tr('viewAll') }} {{ tasks.length }} {{ tr('items') }}
              </button>
            </ReviewCards>
            <template v-if="digest && m === latest">
              <button v-if="!currentDigest && tasks.length" class="checkIn" @click="choose('mine')">
                <CircleDot :size="16" /> {{ tr('viewCurrentTasks') }} · {{ tasks.length }}
              </button>
              <button class="checkIn" @click="emit('board')">
                <Activity :size="16" />{{ tr('board') }}<ChevronRight :size="14" />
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
                v-if="m === latest && m.role === 'user' && source && !thinking && !incomplete"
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
      <div v-if="!thinking && incomplete" role="status" class="retry-inline">
        <span>{{
          incomplete.state === 'interrupted'
            ? tr('interrupted')
            : incomplete.stage.endsWith('。')
              ? label(incomplete.stage)
              : tr('noChangesSaved')
        }}</span>
        <button
          v-if="source && !disconnected"
          :disabled="writing"
          @click="ask(incomplete.input, source).then(bottom)"
        >
          <RotateCcw :size="13" />{{ tr('retry') }}
        </button>
        <button v-if="latest" @click="edit(latest)">{{ tr('editAndResend') }}</button>
      </div>
      <article v-if="selecting" class="waiting-reply" role="status">
        <AgentStatus state="running" :label="tr('readingLocal')" />
      </article>
      <article v-if="pending" class="waiting-reply" role="status" :aria-label="pending.label">
        <span aria-hidden="true"><i></i><i></i><i></i></span
        ><template v-if="pending.motion !== 'thinking'">{{ pending.label }}</template>
      </article>
    </section>
  </main>
  <footer id="composer">
    <div class="composer">
      <button class="pend" v-if="tasks.length && !digest" @click="choose('mine')">
        <CircleDot class="i" :size="15" />{{ tasks.length }} {{ tr('needMyInput')
        }}<ChevronUp :size="15" />
      </button>
      <form id="chatbox" @submit.prevent="send()" @keydown.esc="dismissTray">
        <div class="line quote draft-reference" v-if="quoted">
          <MessageQuote
            :assistant="quoted.role === 'assistant'"
            :time="clock(quoted.created)"
            :text="sharedFiles.get(quoted.id)?.prompt ?? parts(quoted).body"
            @click="origin(quoted.id)"
          />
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
          <Link2 :size="15" /><button class="ell" type="button" @click="emit('open', current.id)">
            {{ current.title }}</button
          ><button type="button" class="icon" :aria-label="tr('unlinkTask')" @click="refTask = 0">
            <X />
          </button>
        </div>
        <div class="line quote" v-if="attachment">
          <Paperclip :size="15" /><button
            class="ell"
            type="button"
            @click="emit('document', attachment)"
          >
            {{ attachment.title }} {{ tr('fullTextIncluded') }}</button
          ><button
            type="button"
            class="icon"
            :aria-label="tr('removeReference')"
            @click="refDoc = 0"
          >
            <X />
          </button>
        </div>
        <div v-if="project" class="line quote">
          <FolderOpen :size="15" /><button type="button" class="ell" @click="reviewing = project">
            {{ tr('projectExcerpt') }} · {{ project.length }}
          </button>
          <button
            type="button"
            class="icon"
            :aria-label="tr('removeProject')"
            @click="project = ''"
          >
            <X />
          </button>
        </div>
        <div
          class="attach-actions line"
          ref="tray"
          @focusout="
            (e) => {
              if (e.relatedTarget && !tray?.contains(e.relatedTarget as Node)) plus = false
            }
          "
        >
          <Button
            variant="icon"
            :aria-label="tr('addContext')"
            :title="tr('addContext')"
            :aria-expanded="plus"
            aria-controls="context-menu"
            @click="
              () => {
                mention = undefined
                plus = !plus
              }
            "
          >
            <Plus :size="19" :class="{ turn: plus }" />
          </Button>
          <input hidden type="file" multiple ref="filePicker" @change="addFiles" />
          <div v-if="plus" class="context-menu" id="context-menu">
            <button
              type="button"
              v-if="!example"
              @click="
                () => {
                  dismissTray()
                  filePicker?.click()
                }
              "
            >
              <FileText :size="16" />{{ tr('addTextFile') }}
            </button>
            <button type="button" v-if="!example" @click="collect(() => desktop.chooseProject())">
              <FolderOpen :size="16" />{{ tr('addFolder') }}
            </button>
            <button type="button" @click="choose('doc')">
              <Paperclip :size="16" />{{ tr('attachFile') }}
            </button>
            <button type="button" @click="choose('task')">
              <Link2 :size="16" />{{ tr('linkTask') }}<kbd>@</kbd>
            </button>
          </div>
          <div
            v-if="mention"
            class="context-menu mention"
            id="mention-options"
            role="listbox"
            :aria-label="tr('linkTask')"
          >
            <button
              type="button"
              role="option"
              v-for="(t, i) in options"
              :id="'mention-' + i"
              :key="t.id"
              :aria-selected="i === active"
              @pointerdown.prevent
              @click="selectMention(t)"
              @mousemove="active = i"
            >
              <StatusMark compact :status="t.status" /><span class="ell">{{ t.title }}</span
              ><kbd>{{ taskNumber(t.id) }}</kbd>
            </button>
            <small v-if="!options.length">{{ tr('noMatchingTasks') }}</small>
          </div>
        </div>
        <textarea
          ref="input"
          id="chat"
          @input="typed"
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
          @keydown="keydown"
          @click="updateMention"
          @compositionend="updateMention"
          @blur="
            () => {
              mention = undefined
              composing = false
            }
          "
          :aria-controls="mention ? 'mention-options' : undefined"
          :aria-activedescendant="mention && options.length ? 'mention-' + active : undefined"
        />
        <div class="tools line">
          <button
            class="send"
            :aria-label="tr('send')"
            :disabled="writing || thinking || selecting || disconnected || !draft.trim()"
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
  <Dialog v-if="reviewing !== undefined" :title="tr('projectExcerpt')" @close="cancelReview">
    <div class="dbody">
      <p>{{ reviewing.length > 7000 ? tr('attachmentLimit') : tr('projectNotice') }}</p>
      <textarea
        class="excerpt"
        rows="11"
        :aria-label="tr('projectExcerpt')"
        v-model="reviewing"
      ></textarea>
      <small>{{ reviewing.length }} / 7000</small>
    </div>
    <div class="dfoot">
      <button class="btn" @click="cancelReview">{{ tr('cancel') }}</button>
      <button
        class="primary"
        :disabled="!reviewing.trim() || reviewing.length > 7000"
        @click="attachProject"
      >
        {{ tr('attachExcerpt') }}
      </button>
    </div>
  </Dialog>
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
          v-for="d in data.docs.filter((d) => !d.image && d.title.includes(query))"
          :key="d.id"
          class="row"
          @click="attach(d)"
        >
          {{ d.title }}
        </button>
        <div v-if="!data.docs.some((d) => !d.image)" class="empty">
          {{ tr('noFilesYet') }}
        </div></template
      >
      <template v-else>
        <button
          v-for="t in (picker === 'mine' ? tasks : data.tasks).filter(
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
<style scoped>
#chatbox {
  position: relative;
}
#chatbox input[hidden] {
  display: none;
}
.context-menu {
  position: absolute;
  z-index: 5;
  bottom: calc(100% + 9px);
  left: 0;
  min-width: 198px;
  padding: 6px;
  border-radius: 15px;
  background: var(--sheet);
  border: 1px solid var(--line);
  box-shadow: 0 6px 30px var(--shadow);
  overflow: auto;
  max-height: min(280px, 36vh);
}
.context-menu button {
  width: 100%;
  padding: 9px 11px;
  gap: 10px;
  justify-content: flex-start;
  font-size: 13px;
  border-radius: 9px;
  white-space: nowrap;
}
.context-menu button:hover,
.context-menu button[aria-selected='true'] {
  background: var(--soft);
}
.context-menu kbd {
  margin-left: auto;
}
.context-menu small {
  display: block;
  padding: 10px;
  color: var(--muted);
}
.mention {
  width: min(360px, 100%);
}
.turn {
  transform: rotate(45deg);
}
</style>
<style scoped>
.excerpt-history {
  font-size: 12px;
  color: var(--secondary);
  margin: 7px 10px;
}
.excerpt-history summary {
  cursor: pointer;
}
.excerpt-history pre {
  white-space: pre-wrap;
  overflow-wrap: anywhere;
  max-height: 240px;
  overflow: auto;
  text-align: left;
}
.retry-inline {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 12px;
  color: var(--muted);
  font-size: 13px;
  margin: 10px 0;
}
.retry-inline button {
  gap: 5px;
  color: var(--ink);
  font-size: 13px;
}
.retry-inline button:hover {
  text-decoration: underline;
}
.excerpt {
  width: 100%;
  line-height: 1.6;
  font-size: 13px;
  padding: 12px;
  margin: 10px 0;
}

.overview-history {
  display: block;
  margin-bottom: 4px;
  color: var(--muted);
  font-size: 12px;
}
.first-note {
  text-align: center;
  color: var(--muted);
  font-size: 13px;
  margin: 12px auto 0;
  max-width: 42ch;
  line-height: 1.6;
}
.first-note button {
  font-size: 12px;
  padding: 2px 5px;
  color: var(--ink);
  text-decoration: underline;
  text-underline-offset: 3px;
}
</style>
