<script setup lang="ts">
import type { Tool } from './domain'
import { ref } from 'vue'
import { Activity, ChevronRight } from '@lucide/vue'
import { desktop, type ModelHistory } from './native'
import { locale, tr } from './i18n'

defineProps<{ tools?: Tool[] }>()
const history = ref<ModelHistory>({ enabled: false, rows: [] })
const expanded = ref(false)
const more = ref(false)
const actions = ref<HTMLButtonElement>()
const busy = ref(false)
function expand() {
  expanded.value = !expanded.value
  more.value = false
  if (expanded.value) void update()
}
const failed = ref(false)
const advice = {
  auth: 'callAuth',
  limit: 'callLimit',
  timeout: 'callTimeout',
  offline: 'callOffline',
  format: 'callFormat',
  service: 'callService',
  process: 'nativeCodexTimedOutOrStoppedYourInput',
  other: 'callOther',
} as const

async function update(enabled: boolean | null = null, clear = false) {
  if (busy.value) return
  busy.value = true
  try {
    history.value = await desktop.modelHistory(enabled, clear)
    failed.value = false
    if (clear || !history.value.rows.length) more.value = false
  } catch {
    failed.value = true
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <button class="pref-route history-toggle" :aria-expanded="expanded" @click="expand">
    <Activity :size="15" />{{ tr('callHistory') }}<ChevronRight class="caret" :size="14" />
  </button>
  <section v-if="expanded" class="pref-group history-panel" :aria-busy="busy">
    <details class="binary-list" v-if="tools?.length">
      <summary>{{ tr('cliLocations') }}</summary>
      <div v-for="t in tools" :key="t.name">
        <b>{{ t.name }}</b><span v-if="!t.supported && t.path"> {{ tr('unsupported') }}</span
        ><small>{{ t.path || tr('notFound') }}</small>
      </div>
    </details>
    <div class="setting line">
      <div class="grow">
        <b>{{ tr('recordCalls') }}</b>
        <small id="history-policy">{{ tr('historyPrivacy') }}</small>
      </div>
      <button
        role="switch"
        class="switch"
        :class="{ on: history.enabled }"
        :aria-label="tr('recordCalls')"
        aria-describedby="history-policy"
        :aria-checked="history.enabled"
        :disabled="busy || failed"
        @click="update(!history.enabled)"
      >
        <i />
      </button>
    </div>
    <p v-if="busy" role="status" class="pref-note">{{ tr('loading') }}</p>
    <div v-if="failed" class="line history-actions">
      <span class="grow" role="alert">{{ tr('historyError') }}</span>
      <button class="btn" :disabled="busy" @click="update()">{{ tr('retry') }}</button>
    </div>
    <template v-else-if="history.enabled">
      <div class="line history-actions">
        <small class="grow">{{ tr('usageScope') }}</small>
        <button class="btn" :disabled="busy" @click="update()">{{ tr('reloadCalls') }}</button>
        <button
          ref="actions"
          class="btn"
          :aria-expanded="more"
          :disabled="busy || !history.rows.length"
          @click="more = !more"
        >
          {{ tr('historyMore') }}
        </button>
      </div>
      <div
        v-if="more"
        class="line history-actions"
        @keydown.esc.stop="
          () => {
            more = false
            actions?.focus()
          }
        "
      >
        <small class="grow">{{ tr('historyClearHint') }}</small>
        <button class="btn" :disabled="busy" @click="update(null, true)">
          {{ tr('eraseCalls') }}
        </button>
      </div>
      <p v-if="!busy && !history.rows.length" class="pref-note" role="status">
        {{ tr('emptyHistory') }}
      </p>
      <div v-for="(row, index) in history.rows" :key="index" class="setting history-row">
        <b>{{ row.service }} · {{ row.model || tr('defaultModel') }}</b>
        <small
          >{{ new Date(row.at * 1000).toLocaleString(locale) }} · {{ row.elapsed }} ms ·
          {{ row.issue ? tr('failed') : tr('replyReceived') }}</small
        >
        <small v-if="row.issue" class="danger">{{ tr(advice[row.issue]) }}</small>
        <small v-if="row.usage.input != null || row.usage.output != null || row.usage.usd != null">
          {{
            [
              row.usage.input != null && tr('inputTokens') + row.usage.input.toLocaleString(locale),
              row.usage.output != null &&
                tr('outputTokens') + row.usage.output.toLocaleString(locale),
              row.usage.usd != null && 'USD ' + row.usage.usd,
            ]
              .filter(Boolean)
              .join(' · ')
          }}
        </small>
        <small v-else>{{ tr('noReportedUsage') }}</small>
      </div>
    </template>
  </section>
</template>

<style scoped>
.binary-list {
  padding: 12px 0;
  border-bottom: 1px solid var(--line);
  font-size: 13px;
}
.binary-list summary {
  cursor: pointer;
}
.binary-list div {
  margin-top: 12px;
  overflow-wrap: anywhere;
}

.history-toggle[aria-expanded='true'] .caret {
  transform: rotate(90deg);
}
.history-panel {
  margin-top: 8px;
  overflow-wrap: anywhere;
}
.history-panel .grow {
  min-width: 0;
}
.history-panel .switch {
  flex: none;
}
.history-actions {
  padding: 10px 0;
  flex-wrap: wrap;
  gap: 8px;
  color: var(--secondary);
}
.history-actions .grow {
  flex: 1 1 200px;
}
.history-panel .btn {
  white-space: normal;
  max-width: 100%;
}
.history-panel .btn:disabled {
  opacity: 0.5;
  cursor: default;
}
.history-panel button:focus-visible,
.history-toggle:focus-visible {
  outline: 2px solid currentColor;
  outline-offset: 3px;
}
.history-row small {
  display: block;
}
</style>
