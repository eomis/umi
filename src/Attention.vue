<script setup lang="ts">
import { tr, label } from './i18n'
import { computed, onMounted, onUnmounted } from 'vue'
import { Check, ChevronRight, Clock3, MessageCircle, RefreshCw, Square } from '@lucide/vue'
import Dialog from './ui/Dialog.vue'
import UmiMark from './ui/UmiMark.vue'
import {
  jobStates,
  formatTime,
  type Task,
  type Pending,
  type CalendarEntry,
  sourceName,
} from './domain'
import { workspace } from './workspace'
import { availableSources, mentionedWorkers } from './providers'
import { sources, workers } from './prefs'
const props = defineProps<{ items: Task[]; dates: CalendarEntry[] }>()
const emit = defineEmits<{
  close: []
  open: [id: number]
  date: [entry: CalendarEntry]
  origin: [id: number]
  connect: []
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
function stop(r: Pending) {
  void change({ kind: 'stop', id: r.id, attempt: r.attempt })
}
</script>
<template>
  <Dialog :title="tr('updates')" :error="error" @close="emit('close')">
    <div class="dbody attention-list">
      <div
        class="empty"
        v-if="!props.items.length && !props.dates.length && !pending.length && !jobs.length"
      >
        {{ tr('allCaughtUp') }}
      </div>
      <template v-if="pending.length">
        <h4>{{ tr('pendingRequests') }}</h4>
        <article v-for="r in pending" :key="r.id" class="pending">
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
            <span class="grow"
              ><b>{{
                r.state === 'running'
                  ? label(r.stage)
                  : r.state === 'failed'
                    ? tr('failed')
                    : r.state === 'interrupted'
                      ? tr('interrupted')
                      : tr('pending')
              }}</b>
              <span class="ell">{{ original(r) }}</span></span
            ><ChevronRight :size="15" />
          </button>
          <small v-if="r.source"
            >{{ r.source }} {{ tr('attempt') }} {{ r.attempt }} {{ tr('separator')
            }}<span v-if="r.state !== 'running'"> · {{ label(r.stage) }}</span></small
          >
          <div class="actions line">
            <button
              v-if="r.state === 'running' || inFlight(r)"
              class="btn"
              :disabled="writing || r.state === 'queued'"
              @click="stop(r)"
            >
              <Square :size="12" />{{ tr('stop') }}
            </button>
            <template v-else>
              <button class="btn" :disabled="writing" @click="retry(r)">
                <RefreshCw :size="13" />{{
                  source && !disconnected
                    ? tr('retryWith') + sourceName(source) + tr('separatorAlt')
                    : tr('chooseModel')
                }}
              </button>
              <button class="ghost" :disabled="writing" @click="stop(r)">
                {{ tr('keepOriginalOnly') }}
              </button>
            </template>
          </div>
        </article>
        <small>{{ tr('retryUsesYourCurrentSettingsStoppedRequests') }}</small>
      </template>
      <template v-if="jobs.length">
        <h4>{{ tr('queue') }}</h4>
        <article v-for="j in jobs" :key="j.id" class="pending">
          <button class="run-input" @click="emit('open', j.task)">
            <UmiMark v-if="j.state === 'running'" motion="working" :size="28" alt="" />
            <span class="grow"
              ><b
                >{{ j.agent || 'UMI' }} · {{ j.preview ? tr('needsReview') : jobStates[j.state] }} ·
                {{ formatTime(j.due) }}</b
              >
              <span class="ell">{{ data.comments.find((c) => c.id === j.input)?.body }}</span></span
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
        <small>{{ tr('runsPauseOnQuitUmiCatchesUp') }}</small>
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
        ><h4>{{ tr('newResults') }}</h4>
        <button v-for="t in items" :key="t.id" class="run-input" @click="emit('open', t.id)">
          <MessageCircle :size="16" /><span class="grow ell">{{ t.title }}</span
          ><ChevronRight :size="14" /></button
      ></template></div
  ></Dialog>
</template>
<style scoped>
.attention-list h4 {
  font-size: 12px;
  color: var(--muted);
  margin: 18px 0 6px;
}
.attention-list h4:first-child {
  margin-top: 0;
}
.pending {
  padding: 0 0 13px;
  margin-bottom: 12px;
  border-bottom: 1px solid var(--line);
}
.run-input {
  width: 100%;
  text-align: left;
  justify-content: flex-start;
  padding: 9px 2px;
  font-size: 14px;
}
.run-input span,
.run-input small {
  display: block;
}
.run-input:hover b {
  text-decoration: underline;
  text-underline-offset: 3px;
}
.pending .ell {
  font-size: 13px;
  margin-top: 3px;
}
.actions {
  margin-top: 10px;
}
.actions .btn {
  max-width: 75%;
  font-size: 12px;
}
.alert-row {
  border-bottom: 1px solid var(--line);
}
</style>
