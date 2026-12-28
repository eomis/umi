<script setup lang="ts">
import { ref } from 'vue'
import type { Preview } from './backup'
import { locale, tr } from './i18n'
import Button from './ui/Button.vue'
import ReviewCheck from './ui/ReviewCheck.vue'
import Dialog from './ui/Dialog.vue'

defineProps<{
  preview: Omit<Preview, 'token'>
  filename: string
  working?: boolean
  blocked?: boolean
  error?: string
}>()
defineEmits<{ close: []; confirm: [] }>()
const confirmed = ref(false)
const counts = [
  ['messages', 'backupMessages'],
  ['tasks', 'tasks'],
  ['docs', 'library'],
  ['dates', 'backupEvents'],
  ['drafts', 'backupDrafts'],
] as const
</script>

<template>
  <Dialog :title="tr('backupConfirm')" :error="error" @close="!working && $emit('close')">
    <div class="dbody restore">
      <bdi class="filename">{{ filename }}</bdi>
      <small
        >{{ new Date(preview.created * 1000).toLocaleString(locale) }} · {{ tr('backupSchema') }}
        {{ preview.schema }}</small
      >
      <dl>
        <div v-for="[field, label] in counts" :key="field">
          <dt>{{ tr(label) }}</dt>
          <dd>{{ preview[field].toLocaleString(locale) }}</dd>
        </div>
      </dl>
      <p>{{ tr('backupOverwrite') }}</p>
      <p>{{ tr('backupPlaintext') }}</p>
      <small>{{ tr('backupSafety') }}</small>
      <ReviewCheck v-model="confirmed" :disabled="working || blocked">{{
        tr('backupTrust')
      }}</ReviewCheck>
    </div>
    <footer class="dfoot">
      <Button :disabled="working" @click="$emit('close')">{{ tr('cancel') }}</Button>
      <Button
        variant="primary"
        :disabled="!confirmed || blocked || working"
        @click="$emit('confirm')"
      >
        {{ working ? tr('backupWorking') : tr('backupReplace') }}
      </Button>
    </footer>
  </Dialog>
</template>

<style scoped>
.filename {
  display: block;
  font-weight: 600;
  overflow-wrap: anywhere;
}
.restore small {
  display: block;
  color: var(--muted);
  font-size: 13px;
  margin-top: 4px;
}
.restore dl {
  display: grid;
  grid-template-columns: repeat(5, minmax(0, 1fr));
  margin: 16px 0;
  padding: 10px 0;
  border-block: 1px solid var(--line);
  text-align: center;
  font-variant-numeric: tabular-nums;
}
.restore dt {
  color: var(--muted);
  font-size: 12px;
}
.restore dd {
  margin: 0;
  font-size: 16px;
  font-weight: 600;
}
.restore p {
  margin: 6px 0;
  color: var(--secondary);
  line-height: 1.55;
}
.sheet .restore label.check {
  margin-top: 15px;
}
.restore input {
  flex: none;
}
</style>
