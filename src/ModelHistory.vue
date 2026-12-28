<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { desktop, type ModelHistory } from './native'
import { locale, tr } from './i18n'

const history = ref<ModelHistory>({ enabled: false, rows: [] })
const busy = ref(false)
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
  } catch {
    failed.value = true
  } finally {
    busy.value = false
  }
}
onMounted(() => update())
</script>

<template>
  <h3 class="pref-section">{{ tr('callHistory') }}</h3>
  <div class="pref-group">
    <div class="setting line history-actions">
      <div class="grow">
        <b>{{ tr('recordCalls') }}</b>
        <small>{{ tr('historyPrivacy') }}</small>
      </div>
      <button v-if="history.enabled || failed" class="btn" :disabled="busy" @click="update()">
        {{ tr('reloadCalls') }}
      </button>
      <button
        v-if="!failed && history.rows.length"
        class="btn"
        :disabled="busy"
        @click="update(null, true)"
      >
        {{ tr('eraseCalls') }}
      </button>
      <button v-if="!failed" class="btn" :disabled="busy" @click="update(!history.enabled)">
        {{ history.enabled ? tr('stopCalls') : tr('startCalls') }}
      </button>
    </div>
    <p v-if="failed" class="pref-note" role="alert">{{ tr('historyError') }}</p>
    <template v-else-if="history.enabled">
      <p v-if="!history.rows.length" class="pref-note" role="status">{{ tr('emptyHistory') }}</p>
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
  </div>
  <p v-if="history.enabled" class="pref-note">{{ tr('usageScope') }}</p>
</template>

<style scoped>
.history-actions {
  flex-wrap: wrap;
}
.history-actions .grow {
  flex-basis: 210px;
}
.history-row {
  overflow-wrap: anywhere;
}
.history-row small {
  display: block;
}
</style>
