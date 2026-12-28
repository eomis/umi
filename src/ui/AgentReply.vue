<script setup lang="ts">
import { computed } from 'vue'
import { ChevronRight, FileText } from '@lucide/vue'
import type { Message, Material } from '../domain'
import { reading, type Reading } from '../reply'
import { label, tr, locale } from '../i18n'
import MarkdownText from './MarkdownText.vue'
const props = defineProps<{ message: Message; doc?: Material }>()
const emit = defineEmits<{
  read: [target: NonNullable<Reading['file']>['target']]
  web: [url: string]
}>()
const content = computed(() => reading(props.message, props.doc))
const count = computed(() =>
  Array.from(content.value.file?.body ?? '').length.toLocaleString(locale.value),
)
function open(url: string) {
  emit('web', url)
}
</script>
<template>
  <MarkdownText v-if="content.summary" :text="content.summary" :open="open" class="agent-bubble" />
  <button
    v-if="content.file"
    class="reply-file"
    type="button"
    @click="emit('read', content.file.target)"
  >
    <span class="file-icon"><FileText :size="21" :stroke-width="1.6" /></span>
    <span class="grow">
      <strong>{{ content.file.title }}</strong>
      <span class="file-info"
        >{{ doc ? label(doc.kind) : tr('readReply') }} · {{ count }}{{ tr('characterCount') }}</span
      >
    </span>
    <ChevronRight class="chevron" :size="16" />
  </button>
</template>
<style scoped>
.reply-file {
  display: flex;
  align-items: center;
  gap: 12px;
  justify-content: flex-start;
  margin-top: 9px;
  max-width: 100%;
  width: 345px;
  padding: 12px 13px;
  text-align: left;
  background: var(--sheet);
  border: 1px solid var(--control-line);
  border-radius: 16px;
  box-shadow: 0 2px 4px var(--shadow-faint);
}
.reply-file:hover {
  background: var(--canvas);
  border-color: var(--line-strong);
}
.file-icon {
  display: grid;
  place-items: center;
  color: var(--ink);
  background: var(--soft);
  border-radius: 11px;
  width: 39px;
  height: 42px;
  flex: none;
}
.reply-file strong {
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
  font-weight: 600;
  font-size: 14px;
  line-height: 1.5;
}
.file-info {
  display: block;
  margin-top: 2px;
  font-size: 12px;
  color: var(--muted);
}
.chevron {
  flex: none;
  color: var(--muted);
}
</style>
