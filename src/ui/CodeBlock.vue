<script setup lang="ts">
import { ref, onUnmounted } from 'vue'
import { Check, Copy } from '@lucide/vue'
import { tr } from '../i18n'
const props = defineProps<{ code: string; lang?: string }>()
const state = ref<'copied' | 'failed'>()
let timer: ReturnType<typeof setTimeout>
onUnmounted(() => clearTimeout(timer))
async function copy() {
  try {
    await navigator.clipboard.writeText(props.code)
    state.value = 'copied'
  } catch {
    state.value = 'failed'
  }
  clearTimeout(timer)
  timer = setTimeout(() => (state.value = undefined), 1800)
}
</script>
<template>
  <div class="code-block">
    <div class="code-top">
      <span class="ell">{{ lang || 'code' }}</span><span v-if="state" role="status">{{
        state === 'copied' ? tr('toolCopied') : tr('copyFailedSelectTheTextAndCopy')
      }}</span>
      <button type="button" :aria-label="tr('copyCode')" :title="tr('copyCode')" @click="copy">
        <Check v-if="state === 'copied'" :size="14" /><Copy v-else :size="14" />
      </button>
    </div>
    <pre><code>{{code}}</code></pre>
  </div>
</template>
<style scoped>
.code-block {
  border: 1px solid var(--control-line);
  border-radius: 12px;
  overflow: hidden;
  background: var(--canvas);
}
.code-top {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 4px 6px 4px 13px;
  user-select: none;
  font-size: 12px;
  color: var(--muted);
  background: var(--hover);
}
.code-top .ell {
  margin-right: auto;
}
.code-top button {
  padding: 6px;
  border-radius: 7px;
}
.code-top button:hover {
  background: var(--hover);
}
.code-block pre {
  margin: 0;
  padding: 12px 14px;
  overflow: auto;
  scrollbar-width: thin;
  white-space: pre;
  tab-size: 2;
  font: inherit;
}
.code-block pre code {
  background: none;
  padding: 0;
}
</style>
