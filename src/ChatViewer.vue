<script setup lang="ts">
import { computed, ref, watch } from 'vue'
import {
  ChevronLeft,
  ChevronRight,
  ExternalLink,
  Maximize2,
  X,
  FileText,
  Link as LinkIcon,
  Check,
  Copy,
} from '@lucide/vue'
import { tr, systemReply } from './i18n'
import { workspace } from './workspace'
import { formatTime, taskNumber, states, type Material } from './domain'
import { desktop } from './native'
import { profile } from './prefs'
import { pageUrl, type PreviewTarget } from './viewer'
import MarkdownText from './ui/MarkdownText.vue'
import Preview from './Preview.vue'
import Button from './ui/Button.vue'
import LinkText from './ui/LinkText.vue'
import StatusMark from './ui/StatusMark.vue'
import UmiMark from './ui/UmiMark.vue'
const props = defineProps<{ target: PreviewTarget; canBack: boolean; canForward: boolean }>()
const emit = defineEmits<{
  back: []
  forward: []
  close: []
  visit: [target: PreviewTarget]
  expand: [id: number]
  document: [item: Material]
}>()
const { data } = workspace()
const id = computed(() => (props.target.kind === 'web' ? undefined : props.target.id))
const task = computed(() =>
  props.target.kind === 'task' ? data.value.tasks.find((t) => t.id === id.value) : undefined,
)
const doc = computed(() =>
  props.target.kind === 'document' ? data.value.docs.find((d) => d.id === id.value) : undefined,
)
const url = computed(() => (props.target.kind === 'web' ? pageUrl(props.target.url) : undefined))
const host = computed(() => (url.value ? new URL(url.value).hostname : ''))
const comments = computed(() => data.value.comments.filter((c) => c.task === id.value))
const files = computed(() => data.value.docs.filter((d) => d.task === id.value))
const copied = ref(false)
const failed = ref('')
const body = ref<HTMLElement>()
watch(
  () => props.target,
  () => {
    copied.value = false
    failed.value = ''
    if (body.value) body.value.scrollTop = 0
  },
)
async function openBrowser() {
  if (!url.value) return
  try {
    await desktop.openWeb(url.value)
  } catch {
    failed.value = tr('browserFailed')
  }
}
const bodyText = computed(() =>
  props.target.kind === 'snapshot'
    ? props.target.body
    : doc.value?.image
      ? undefined
      : doc.value?.body,
)
async function copyText(text: string) {
  try {
    await navigator.clipboard.writeText(text)
    copied.value = true
  } catch {
    failed.value = tr('copyFailedSelectTheTextAndCopy')
  }
}
function page(address: string) {
  emit('visit', { kind: 'web', url: address })
}
</script>
<template>
  <aside id="viewer" :aria-label="tr('sideViewer')">
    <header data-tauri-drag-region>
      <Button variant="icon" :aria-label="tr('back')" :disabled="!canBack" @click="emit('back')"
        ><ChevronLeft :size="16"
      /></Button>
      <Button
        variant="icon"
        :aria-label="tr('viewerNext')"
        :disabled="!canForward"
        @click="emit('forward')"
        ><ChevronRight :size="16"
      /></Button>
      <b class="ell" data-tauri-drag-region>{{
        task ? taskNumber(task.id) : host || tr('document')
      }}</b>
      <Button
        v-if="task"
        variant="icon"
        :aria-label="tr('openInDialog')"
        :title="tr('openInDialog')"
        @click="emit('expand', task.id)"
        ><Maximize2 :size="15"
      /></Button>
      <Button
        v-if="bodyText"
        variant="icon"
        :aria-label="tr('copyText')"
        :title="tr('copyText')"
        @click="copyText(bodyText)"
      >
        <component :is="copied ? Check : Copy" :size="15" />
      </Button>
      <Button
        v-if="doc"
        variant="icon"
        :aria-label="tr('viewFile')"
        :title="tr('viewFile')"
        @click="emit('document', doc)"
        ><Maximize2 :size="15"
      /></Button>
      <template v-if="url">
        <Button
          variant="icon"
          :aria-label="tr('copyUrl')"
          :title="tr('copyUrl')"
          @click="copyText(url)"
          ><component :is="copied ? Check : LinkIcon" :size="15"
        /></Button>
        <Button
          variant="icon"
          :aria-label="tr('browserOpen')"
          :title="tr('browserOpen')"
          @click="openBrowser"
          ><ExternalLink :size="15"
        /></Button>
      </template>
      <Button variant="icon" :aria-label="tr('close')" :title="tr('close')" @click="emit('close')"
        ><X :size="17"
      /></Button>
    </header>
    <template v-if="url">
      <div class="address ell" :title="url">{{ url }}</div>
      <!-- Keep outside scripts, same-origin privileges, forms, popups and top navigation disabled. -->
      <iframe
        :key="url"
        :title="tr('webPage')"
        sandbox=""
        referrerpolicy="no-referrer"
        :src="url"
      ></iframe>
      <footer>
        <ExternalLink :size="13" /><span>{{ failed || tr('webHint') }}</span>
      </footer>
    </template>
    <div v-else class="reading-body" ref="body">
      <small role="alert" v-if="failed">{{ failed }}</small>
      <template v-if="task">
        <small class="line"
          ><StatusMark :status="task.status" compact />{{ states[task.status] }}</small
        >
        <h1>{{ task.title }}</h1>
        <p v-if="task.description"><LinkText :text="task.description" @open="page" /></p>
        <button
          v-for="file in files"
          :key="file.id"
          class="file"
          @click="emit('visit', { kind: 'document', id: file.id })"
        >
          <FileText :size="15" /><span class="ell">{{ file.title }}</span
          ><ChevronRight :size="14" />
        </button>
        <h2>
          {{ tr('comments') }} <small>{{ comments.length }}</small>
        </h2>
        <article v-for="c in comments" :key="c.id">
          <div class="author">
            <template v-if="c.role === 'assistant'"><UmiMark :size="28" /><b>umi</b></template>
            <b v-else>{{ profile === '我' ? tr('me') : profile }}</b>
            <time>{{ formatTime(c.created) }}</time>
          </div>
          <MarkdownText
            v-if="c.role === 'assistant'"
            :text="c.run ? systemReply(c.body) : c.body"
            :open="page"
          />
          <p v-else><LinkText :text="c.body" @open="page" /></p>
        </article>
      </template>
      <template v-else-if="target.kind === 'snapshot'">
        <h1>{{ target.title }}</h1>
        <MarkdownText v-if="target.markdown" :text="target.body" :open="page" />
        <p v-else><LinkText :text="target.body" @open="page" /></p>
      </template>
      <template v-else-if="doc">
        <h1>{{ doc.title }}</h1>
        <Preview :key="doc.id" :entry="doc" :open="page" />
      </template>
      <p v-else>{{ tr('notFound') }}</p>
    </div>
  </aside>
</template>
<style scoped>
#viewer {
  flex: 0 1 auto;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  margin: 7px 7px 7px 0;
  border-radius: 18px;
  background: var(--sheet);
  box-shadow:
    0 1px 4px var(--shadow-soft),
    0 0 0 1px var(--shadow-soft);
  font-size: 14px;
}
:global(.mac-desktop #viewer) {
  margin-top: 0;
}
header,
footer {
  display: flex;
  align-items: center;
  gap: 2px;
  flex: none;
  padding: 0 12px;
}
header {
  height: 53px;
  border-bottom: 1px solid var(--line);
}
header b {
  flex: 1;
  padding: 0 6px;
  font-size: 13px;
  color: var(--muted);
  font-weight: 500;
}
header button:disabled {
  opacity: 0.32;
}
.reading-body {
  padding: 24px;
  overflow: auto;
  overflow-wrap: anywhere;
  overscroll-behavior: contain;
  scrollbar-width: thin;
}
h1 {
  font-size: 21px;
  letter-spacing: -0.5px;
  line-height: 1.45;
  margin: 4px 0 12px;
}
h2 {
  font-size: 14px;
  letter-spacing: 0;
  border-top: 1px solid var(--line);
  padding-top: 18px;
  margin: 22px 0 16px;
}
p,
.reading-body :deep(.paper:not(.umi-prose)) {
  white-space: pre-wrap;
  color: var(--secondary);
  line-height: 1.7;
}
.author {
  display: flex;
  align-items: center;
  gap: 8px;
  font-size: 13px;
  margin: 0 0 8px;
}
time,
small,
footer,
.address {
  font-size: 12px;
  color: var(--muted);
  font-weight: 400;
}
article {
  margin: 0 0 22px;
}
.file {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 8px;
  padding: 11px 13px;
  border-radius: 12px;
  width: 100%;
  background: var(--canvas);
  font-size: 13px;
  margin-top: 10px;
}
.file:hover {
  background: var(--tint);
}
.file span {
  flex: 1;
  text-align: left;
}
iframe {
  width: 100%;
  flex: 1;
  min-height: 0;
  border: 0;
}
.address {
  padding: 10px 16px;
  user-select: text;
}
footer {
  padding: 10px 14px;
  justify-content: flex-start;
  border-top: 1px solid var(--line);
  gap: 12px;
}
:global(#workspace.reading .conversation),
:global(#workspace.reading .composer) {
  max-width: calc(100% - 32px);
}
:global(#workspace.reading .receipt) {
  flex-wrap: wrap;
}
:global(#workspace.reading .context-menu) {
  max-width: 100%;
}
:global(#workspace.reading #main .msg) {
  max-width: 100%;
}
:global(#workspace.reading #main .askLine) {
  gap: 6px;
}
:global(#workspace.reading .askLine .at) {
  white-space: normal;
  font-size: 12px;
}
@media (min-width: 1480px) {
  :global(#workspace.reading .conversation),
  :global(#workspace.reading .composer) {
    max-width: min(var(--width), 100% - 54px);
  }
}
</style>
