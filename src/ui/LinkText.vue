<script setup lang="ts">
import { computed } from 'vue'
import { pageUrl } from '../viewer'
const props = defineProps<{ text: string }>()
const emit = defineEmits<{ open: [url: string] }>()
// Preserve plain text. Never interpret HTML from a note, remote page or model.
const segments = computed(() => {
  const chunks: { text: string; url?: string }[] = []
  let start = 0
  for (const m of props.text.matchAll(/https:\/\/[^\s<>"'，。！？、；（）【】]+/gi)) {
    const text = m[0].replace(/[.,;!?)\]}]+$/, '')
    const url = pageUrl(text)
    if (!url) continue
    chunks.push({ text: props.text.slice(start, m.index) }, { text, url })
    start = m.index + text.length
  }
  chunks.push({ text: props.text.slice(start) })
  return chunks
})
</script>
<template>
  <template v-for="(s, i) in segments" :key="i"
    ><button
      type="button"
      class="page-link"
      v-if="s.url"
      :title="s.url"
      @click="emit('open', s.url)"
    >
      {{ s.text }}</button
    ><template v-else>{{ s.text }}</template></template
  >
</template>
<style scoped>
.page-link {
  display: inline;
  text-align: left;
  line-height: inherit;
  overflow-wrap: anywhere;
  user-select: text;
  text-decoration: underline;
  text-decoration-color: var(--line-strong);
  text-underline-offset: 3px;
}
.page-link:hover {
  text-decoration-color: currentColor;
}
</style>
