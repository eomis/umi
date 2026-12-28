<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { tr, label } from './i18n'
import { workspace } from './workspace'
import { desktop } from './native'
import { example } from './prefs'
import { formatTime, type Material } from './domain'
import MarkdownText from './ui/MarkdownText.vue'
import { compareLines, previewText } from './library'
const props = defineProps<{ entry: Material; open?: (url: string) => void }>()
const { data } = workspace()
const image = ref(''),
  failed = ref(false),
  base = ref(0)
onMounted(async () => {
  if (!props.entry.image) return
  try {
    const url = example ? props.entry.body : await desktop.attachment(props.entry.id)
    if (!/^data:image\/(png|jpeg);base64,[A-Za-z0-9+/=]+$/.test(url)) throw Error()
    image.value = url
  } catch {
    failed.value = true
  }
})
const versions = computed(() =>
  data.value.docs.filter(
    (d) =>
      d.id !== props.entry.id &&
      !d.image &&
      (props.entry.task ? d.task === props.entry.task : d.title === props.entry.title && !d.task),
  ),
)
const comparison = computed(() => {
  const old = versions.value.find((d) => d.id === base.value)
  return old ? compareLines(old.body, props.entry.body) : []
})
const text = computed(() => previewText(props.entry.title, props.entry.body))
</script>
<template>
  <small>{{ label(entry.kind) }} · {{ formatTime(entry.created) }}</small>
  <template v-if="entry.image">
    <p v-if="failed" role="alert">{{ tr('badAttachment') }}</p>
    <img v-else-if="image" :src="image" :alt="entry.title" @error="failed = true" />
  </template>
  <template v-else>
    <label v-if="versions.length"
      >{{ tr('compareWith')
      }}<select v-model="base">
        <option :value="0">{{ tr('singleFile') }}</option>
        <option v-for="d in versions" :key="d.id" :value="d.id">
          {{ d.title }} · {{ formatTime(d.created) }} · #{{ d.id }}
        </option>
      </select></label
    >
    <template v-if="base && versions.some((d) => d.id === base)">
      <p>
        {{ tr('removedLines') }} {{ comparison.filter((r) => r.kind === 'removed').length }} ·
        {{ tr('addedLines') }} {{ comparison.filter((r) => r.kind === 'added').length }}
      </p>
      <div class="diff">
        <span v-for="(line, i) in comparison" :key="i" :class="line.kind"
          >{{ line.kind === 'removed' ? '− ' : line.kind === 'added' ? '+ ' : '  '
          }}{{ line.text }}</span
        >
      </div>
    </template>
    <pre v-else-if="/\.(json|csv|tsv|log|xml|html|ya?ml)$/i.test(entry.title)">{{ text }}</pre>
    <MarkdownText
      v-else-if="
        /\.(md|markdown)$/i.test(entry.title) ||
        (entry.kind === '文档' && !/\.[a-z0-9]{1,8}$/i.test(entry.title))
      "
      class="paper"
      :text="text"
      :open="open"
    />
    <p v-else class="paper">{{ text }}</p>
  </template>
</template>
<style scoped>
img {
  display: block;
  max-width: 100%;
  max-height: 55vh;
  margin: 16px auto;
  object-fit: contain;
}
label {
  display: block;
  margin: 16px 0;
}
pre,
.diff {
  font:
    13px/1.65 ui-monospace,
    monospace;
  white-space: pre-wrap;
  overflow-wrap: anywhere;
}
.diff span {
  display: block;
  padding: 0 6px;
  min-height: 1.65em;
}
.removed {
  background: var(--diff-removed-bg);
  color: var(--diff-removed-text);
}
.added {
  background: var(--diff-added-bg);
  color: var(--diff-added-text);
}
</style>
