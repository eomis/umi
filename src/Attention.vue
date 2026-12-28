<script setup lang="ts">
import { tr, label } from './i18n'
import { computed, ref, onMounted, onUnmounted } from 'vue'
import {
  Cable,
  Fingerprint,
  Boxes,
  ShieldCheck,
  Settings,
  ArrowLeft,
  Check,
  ChevronRight,
  Clock3,
  MessageCircle,
  RefreshCw,
  Square,
} from '@lucide/vue'
import Dialog from './ui/Dialog.vue'
import StatusMark from './ui/StatusMark.vue'
import AgentStatus from './ui/AgentStatus.vue'
import Button from './ui/Button.vue'
import UmiMark from './ui/UmiMark.vue'
import {
  jobStates,
  sourceName,
  formatTime,
  type Task,
  type SettingsPage,
  type Pending,
  type CalendarEntry,
} from './domain'
import { workspace } from './workspace'
import { availableSources, mentionedWorkers, providerSummary } from './providers'
import { sources, workers } from './prefs'
const props = defineProps<{ items: Task[]; dates: CalendarEntry[]; chat?: boolean }>()
const preferences = ref(false)
const emit = defineEmits<{
  close: []
  open: [id: number]
  preview: [id: number]
  date: [entry: CalendarEntry]
  origin: [id: number]
  connect: []
  configure: [page: SettingsPage]
}>()
const {
  data,
  activity,
  jobs,
  job,
  refreshActivity,
  error,
  source,
  disconnected,
  tools,
  thinking,
  busy,
  ask,
  respondComment,
  change,
  writing,
} = workspace()
const available = computed(() => availableSources(sources.value, tools.value))
const pending = computed(() => data.value.pending ?? [])
const groups = computed(() => [
  {
    title: tr('unanswered'),
    rows: pending.value.filter((r) => ['failed', 'interrupted'].includes(r.state)),
  },
  {
    title: tr('currentWork'),
    rows: pending.value.filter((r) => ['running', 'queued'].includes(r.state)),
  },
])
const replies = computed(() => {
  const latest = new Map<number, string>()
  for (const comment of data.value.comments)
    if (comment.role === 'assistant') latest.set(comment.task, comment.body)
  return latest
})
const model = computed(() => {
  const p = source.value
  if (!p) return tr('notesOnly')
  if (disconnected.value) return providerSummary(p) + tr('unavailable')
  return 'path' in p && !p.model
    ? providerSummary(p) + ' · ' + tr('defaultModel')
    : providerSummary(p)
})
// Opening a task isn't work by umi. Count only recorded assistant contributions.
const recent = computed(() => {
  const skip = new Set([
    ...props.items.map((t) => t.id),
    ...pending.value.map((r) => r.lane),
    ...jobs.value.map((j) => j.task),
  ])
  const last = new Map<number, number>()
  for (const m of [...data.value.comments, ...data.value.messages]) {
    if (m.role !== 'assistant' || !m.task || m.undone || skip.has(m.task)) continue
    last.set(m.task, Math.max(m.created, last.get(m.task) ?? 0))
  }
  return data.value.tasks
    .filter((t) => !t.archived && last.has(t.id))
    .map((task) => ({ task, at: last.get(task.id)! }))
    .sort((a, b) => b.at - a.at)
    .slice(0, 4)
})
const shortcuts = computed(
  () =>
    [
      ['model', Cable, tr('connections')],
      ['agent', Boxes, 'Agents'],
      ['memory', Fingerprint, tr('memory')],
      ['auth', ShieldCheck, tr('profileAccess')],
    ] as const,
)
// Only refresh the small run list while the panel is visible.
function refresh() {
  if (
    !document.hidden &&
    (busy.value.length || thinking.value || pending.value.some((r) => r.state === 'running'))
  )
    void refreshActivity()
}
onMounted(refresh)
const tick = window.setInterval(refresh, 1000)
onUnmounted(() => window.clearInterval(tick))
function original(r: Pending) {
  return (
    (r.lane ? data.value.comments : data.value.messages).find((m) => m.id === r.input)?.body ?? ''
  )
}
function inFlight(r: Pending) {
  return r.lane ? busy.value.includes(r.lane) : thinking.value
}
function retry(r: Pending) {
  const provider = source.value
  if (!provider || disconnected.value) {
    emit('connect')
    return
  }
  if (inFlight(r)) return
  error.value = ''
  if (r.lane) {
    const agents = mentionedWorkers(original(r), workers.value, available.value)
    if (agents.length > 1) {
      error.value = tr('severalAgentsWereMentionedChooseOneIn')
      return
    }
    void respondComment(r.lane, r.input, provider, agents)
  } else void ask(r.input, provider)
}
function back(e: KeyboardEvent) {
  if (!preferences.value) return
  e.preventDefault()
  preferences.value = false
}
function stop(r: Pending) {
  void change({ kind: 'stop', id: r.id, attempt: r.attempt })
}
</script>
<template>
  <Dialog
    class="umi-panel"
    :title="preferences ? tr('settings') : props.chat ? tr('umiPanel') : tr('updates')"
    :error="error"
    @close="emit('close')"
    @keydown.esc="back"
  >
    <template #actions v-if="props.chat">
      <Button
        variant="icon"
        :aria-label="preferences ? tr('back') : tr('settings')"
        :title="preferences ? tr('back') : tr('settings')"
        @click="preferences = !preferences"
      >
        <ArrowLeft v-if="preferences" :size="16" /><Settings v-else :size="16" />
      </Button>
    </template>
    <div v-if="preferences" class="dbody shortcuts">
      <button v-for="[key, icon, name] in shortcuts" :key="key" @click="emit('configure', key)">
        <component :is="icon" :size="16" /><span class="grow">{{ name }}</span
        ><ChevronRight :size="14" />
      </button>
    </div>
    <div v-else class="dbody attention-list">
      <button v-if="props.chat" class="run-input model-row" @click="emit('connect')">
        <span class="grow"
          ><small>{{ tr('currentModel') }}</small
          ><b>{{ model }}</b></span
        ><ChevronRight :size="14" />
      </button>
      <div
        class="empty"
        v-if="
          !props.chat &&
          !props.items.length &&
          !props.dates.length &&
          !pending.length &&
          !jobs.length
        "
      >
        {{ tr('allCaughtUp') }}
      </div>
      <template v-for="group in groups" :key="group.title">
        <h4 v-if="group.rows.length">{{ group.title }}</h4>
        <article v-for="r in group.rows" :key="r.id" class="pending">
          <button
            class="run-input"
            @click="r.lane ? emit('open', r.lane) : emit('origin', r.input)"
          >
            <UmiMark
              v-if="activity.calls.get(r.lane)?.input === r.input"
              :motion="activity.calls.get(r.lane)?.motion"
              :size="28"
              alt=""
            />
            <span class="grow">
              <b class="run-summary">
                <span class="ell">{{
                  r.lane
                    ? (data.tasks.find((t) => t.id === r.lane)?.title ?? tr('task'))
                    : tr('chat')
                }}</span>
                <AgentStatus
                  :state="
                    r.state === 'running' ? 'running' : r.state === 'queued' ? 'waiting' : 'failed'
                  "
                  :label="
                    r.state === 'running'
                      ? label(r.stage)
                      : r.state === 'failed'
                        ? tr('failed')
                        : r.state === 'interrupted'
                          ? tr('interrupted')
                          : tr('pending')
                  "
                />
              </b>
              <span class="ell">{{ original(r) }}</span></span
            ><ChevronRight :size="15" />
          </button>
          <small v-if="r.state === 'failed'">{{
            r.stage.endsWith('。') ? label(r.stage) : tr('noChangesSaved')
          }}</small>
          <small v-else-if="r.state === 'interrupted'">{{ tr('interruptedHint') }}</small>
          <div class="actions line">
            <Button
              v-if="r.state === 'running' || inFlight(r)"
              :disabled="writing || r.state === 'queued'"
              @click="stop(r)"
            >
              <Square :size="12" />{{ tr('stop') }}
            </Button>
            <template v-else>
              <Button
                :disabled="writing"
                :title="
                  source && !disconnected
                    ? tr('retryWith') + sourceName(source) + tr('separatorAlt')
                    : undefined
                "
                @click="retry(r)"
              >
                <RefreshCw :size="13" />{{
                  source && !disconnected ? tr('retry') : tr('chooseModel')
                }}
              </Button>
              <Button variant="ghost" :disabled="writing" @click="stop(r)">
                {{ tr('skipRetry') }}
              </Button>
            </template>
          </div>
        </article>
      </template>
      <template v-if="jobs.length">
        <h4>{{ tr('queue') }}</h4>
        <article v-for="j in jobs" :key="j.id" class="pending">
          <button class="run-input" @click="emit('open', j.task)">
            <UmiMark
              v-if="j.state === 'running' || (j.state === 'prepared' && !!j.reason)"
              :motion="j.state === 'prepared' ? 'waiting' : 'working'"
              :size="28"
              alt=""
            />
            <span class="grow">
              <b class="run-summary"
                ><span class="ell">{{
                  data.tasks.find((t) => t.id === j.task)?.title ?? tr('resultTask')
                }}</span>
                <small>{{ j.preview ? tr('needsReview') : jobStates[j.state] }}</small></b
              >
              <span class="ell">{{ data.comments.find((c) => c.id === j.input)?.body }}</span>
              <small>{{ j.agent || 'umi' }} · {{ formatTime(j.due) }}</small> </span
            ><ChevronRight :size="15" />
          </button>
          <small v-if="j.reason">{{ label(j.reason) }}</small>
          <details v-if="j.preview">
            <summary>{{ tr('viewResult') }}</summary>
            <p class="paper">{{ j.preview }}</p>
          </details>
          <div class="actions line">
            <button
              class="btn"
              v-if="j.preview"
              :disabled="writing"
              @click="job({ kind: 'accept', id: j.id, attempt: j.attempt })"
            >
              {{ tr('saveToLibrary') }}
            </button>
            <button
              class="btn"
              v-else-if="['paused', 'failed', 'interrupted'].includes(j.state)"
              :disabled="writing"
              @click="job({ kind: 'retry', id: j.id, attempt: j.attempt })"
            >
              {{ tr('retryWithCurrentSettings') }}
            </button>
            <button
              class="ghost"
              :disabled="writing"
              @click="job({ kind: 'cancel', id: j.id, attempt: j.attempt })"
            >
              {{ j.preview ? tr('discardResult') : tr('cancelRun') }}
            </button>
          </div>
        </article>
      </template>
      <template v-if="dates.length">
        <h4>{{ tr('dueReminders') }}</h4>
        <div class="line alert-row" v-for="d in dates" :key="d.id">
          <button class="run-input grow" @click="d.task ? emit('open', d.task) : emit('date', d)">
            <Clock3 :size="16" /><span class="grow"
              ><b>{{ d.title }}</b
              ><small>{{ label(d.kind) }} · {{ d.day }} {{ d.time }}</small></span
            >
          </button>
          <button
            class="icon"
            :aria-label="tr('dismissAlt') + d.title"
            :title="tr('dismissAltAlt')"
            @click="change({ kind: 'acknowledge', id: d.id, day: d.day, time: d.time })"
          >
            <Check />
          </button></div
      ></template>
      <template v-if="items.length"
        ><h4>{{ tr('unreadTaskReplies') }}</h4>
        <button v-for="t in items" :key="t.id" class="run-input" @click="emit('open', t.id)">
          <MessageCircle :size="16" /><span class="grow"
            ><b class="ell">{{ t.title }}</b
            ><small class="ell">{{ replies.get(t.id) }}</small></span
          ><ChevronRight :size="14" /></button
      ></template>
      <template v-if="props.chat && recent.length">
        <h4>{{ tr('recentlyHandled') }}</h4>
        <button
          v-for="{ task, at } in recent"
          :key="task.id"
          class="run-input recent-task"
          @click="emit('preview', task.id)"
        >
          <StatusMark compact :status="task.status" /><span class="grow ell">{{ task.title }}</span>
          <small>{{ formatTime(at) }}</small>
        </button>
      </template>
    </div>
  </Dialog>
</template>
<style scoped>
#app .umi-panel.sheet {
  margin: 14px 14px auto auto;
  width: 384px;
  max-height: calc(100dvh - 28px);
  border-radius: 18px;
}
.umi-panel::backdrop {
  background: rgb(20 20 20 / 6%);
  backdrop-filter: none;
}
#app .umi-panel :deep(.dhead) {
  padding: 12px 14px 12px 21px;
  border-bottom: 1px solid var(--line);
  gap: 4px;
}
.umi-panel :deep(.dhead h3) {
  font-size: 15px;
}
.umi-panel :deep(.dhead button:first-of-type) {
  order: 1;
}
.umi-panel .dbody {
  padding: 10px 12px 12px;
}
.umi-panel .empty {
  font-size: 13px;
  padding: 28px 0;
}
.attention-list h4 {
  font-size: 12px;
  color: var(--muted);
  font-weight: 500;
  margin: 12px 9px 2px;
}
.attention-list h4:first-child {
  margin-top: 3px;
}
.umi-panel .run-input,
.shortcuts button {
  text-align: left;
  display: flex;
  width: 100%;
  padding: 9px;
  border-radius: 10px;
  justify-content: flex-start;
  gap: 10px;
  font-size: 13.5px;
}
.umi-panel .run-input:hover,
.shortcuts button:hover {
  background: var(--hover);
}
.run-input > svg,
.shortcuts svg {
  color: var(--muted);
}
.run-input > span,
.run-input small,
.run-input .ell {
  display: block;
  min-width: 0;
}
.run-input .grow {
  overflow: hidden;
}
.run-input b {
  font-size: 13.5px;
  font-weight: 550;
}
.run-input small {
  font-size: 12px;
  white-space: nowrap;
}
.run-summary {
  display: flex;
  align-items: center;
  gap: 10px;
  justify-content: space-between;
}
.run-summary [data-slot='agent-status'] {
  flex: none;
}
.umi-panel .model-row {
  background: var(--soft);
  padding: 11px 13px;
  border-radius: 13px;
}
.model-row b {
  display: block;
  overflow-wrap: anywhere;
  margin-top: 2px;
}
.recent-task small {
  flex: none;
  font-variant-numeric: tabular-nums;
}
.pending + .pending {
  border-top: 1px solid var(--line);
}
.pending .grow > .ell {
  margin-top: 2px;
}
.pending > small {
  display: block;
  font-size: 12px;
  color: var(--muted);
  line-height: 1.6;
  margin: 0 9px 5px;
}
.actions {
  padding: 4px 9px 9px;
  gap: 6px;
}
.actions button {
  font-size: 12px;
  min-height: 28px;
  height: auto;
  padding: 4px 9px;
}
.pending details {
  margin: 4px 9px;
}
.alert-row {
  padding-right: 4px;
}
</style>
