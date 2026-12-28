<script setup lang="ts">
import { nextTick, ref } from 'vue'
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
  savedPath,
  checkUpdates,
  downloadUpdate,
} from './updates'
const result = ref<HTMLElement>()
async function showResult(operation: () => Promise<void>) {
  await operation()
  await nextTick()
  result.value?.scrollIntoView({ block: 'nearest' })
}
</script>
<template>
  <h3 class="pref-section">{{ tr('appUpdates') }}</h3>
  <div class="pref-group updates">
    <div class="setting line">
      <div class="grow">
        <b>UMI {{ version }}</b>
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
            <b>{{ tr('updateAvailable') }} · UMI {{ available.version }}</b>
            <small :class="{ danger: available.signing === 'unsigned' }">{{
              tr(available.signing)
            }}</small>
          </div>
          <Button v-if="!savedPath" :disabled="!!busy" @click="showResult(downloadUpdate)">
            {{ tr(busy === 'downloading' ? 'updateDownloading' : 'updateDownload') }}
          </Button>
        </div>
        <small>{{ available.name }} · {{ (available.size / 1048576).toFixed(1) }} MB</small>
        <small class="digest">SHA-256 · {{ available.sha256 }}</small>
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
