<script setup lang="ts">
import { nextTick, onMounted, ref, useId } from 'vue'
import { version } from '../package.json'
import { tr } from './i18n'
import { example } from './prefs'
import Button from './ui/Button.vue'
import {
  autoCheck,
  available,
  busy,
  current,
  failure,
  hasUpdate,
  savedPath,
  checkUpdates,
  downloadUpdate,
} from './updates'
const result = ref<HTMLElement>()
const heading = ref<HTMLElement>()
const releaseTitle = ref<HTMLElement>()
const signingId = useId()
// Only move focus when arriving with an update. A background check must not interrupt editing.
onMounted(() => {
  if (!hasUpdate.value) return
  releaseTitle.value?.focus({ preventScroll: true })
  heading.value?.scrollIntoView({ block: 'start' })
})
async function showResult(operation: () => Promise<void>) {
  await operation()
  await nextTick()
  result.value?.scrollIntoView({ block: 'nearest' })
}
</script>
<template>
  <h3 ref="heading" class="pref-section">{{ tr('appUpdates') }}</h3>
  <div class="pref-group updates">
    <div class="setting line">
      <div class="grow">
        <b>umi {{ version }}</b>
        <small>{{ tr(example ? 'updateDemo' : 'updatePrivacy') }}</small>
      </div>
      <Button :disabled="example || !!busy" @click="showResult(checkUpdates)">{{
        tr(busy === 'checking' ? 'checkingUpdates' : 'checkUpdates')
      }}</Button>
    </div>
    <div v-if="!example" class="setting line">
      <b class="grow">{{ tr('checkOnLaunch') }}</b>
      <button
        class="switch"
        role="switch"
        :class="{ on: autoCheck }"
        :aria-checked="autoCheck"
        :aria-label="tr('checkOnLaunch')"
        @click="autoCheck = !autoCheck"
      >
        <i />
      </button>
    </div>
    <div ref="result" role="status" aria-live="polite">
      <div v-if="available" class="setting">
        <div class="line">
          <div class="grow">
            <h4 ref="releaseTitle" tabindex="-1" :aria-describedby="signingId">
              {{ tr('updateAvailable') }} · umi {{ available.version }}
            </h4>
            <small :id="signingId" :class="{ danger: available.signing === 'unsigned' }">{{
              tr(available.signing)
            }}</small>
          </div>
          <Button
            v-if="!savedPath"
            :aria-describedby="signingId"
            :disabled="!!busy"
            @click="showResult(downloadUpdate)"
          >
            {{ tr(busy === 'downloading' ? 'updateDownloading' : 'updateDownload') }}
          </Button>
        </div>
        <small>{{ available.name }} · {{ (available.size / 1048576).toFixed(1) }} MB</small>
        <details :key="available.sha256">
          <summary>{{ tr('updateChecksum') }}</summary>
          <small class="digest">{{ available.sha256 }}</small>
        </details>
        <small v-if="savedPath">{{ tr('updateSaved') }} {{ savedPath }}</small>
        <small v-if="savedPath">{{
          tr(available.signing === 'notarized' ? 'updateMac' : 'updateWindows')
        }}</small>
      </div>
      <small v-if="current" class="result">{{ tr('updateCurrent') }}</small>
      <small v-if="failure" class="result danger">{{ tr(failure) }}</small>
    </div>
  </div>
</template>
<style scoped>
.updates small {
  overflow-wrap: anywhere;
  user-select: text;
}
.updates .result {
  margin: 0;
  padding-block: 12px;
}
.updates h4 {
  margin: 0;
  font-size: 14.5px;
  line-height: 1.55;
  font-weight: 600;
}
.updates .danger {
  font-weight: 600;
}
.updates summary {
  margin-top: 4px;
  width: fit-content;
  cursor: pointer;
  color: var(--secondary);
  font-size: 13px;
}
.updates summary:hover {
  color: var(--ink);
}
.updates summary:focus-visible,
.updates h4:focus-visible {
  outline: 2px solid var(--focus);
  outline-offset: 2px;
  border-radius: 4px;
}
.updates .digest {
  font:
    12px/1.5 ui-monospace,
    monospace;
}
.updates .line {
  gap: 12px;
}
.updates .setting:has(+ [role='status']:empty) {
  border-bottom: none;
}
</style>
