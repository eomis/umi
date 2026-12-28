<script setup lang="ts">
import { computed, onBeforeUnmount, ref } from 'vue'
import { Download, FolderOpen, Upload } from '@lucide/vue'
import { collect, restore, type Preview } from './backup'
import { desktop } from './native'
import { tr } from './i18n'
import { workspace } from './workspace'
import Button from './ui/Button.vue'
import Dialog from './ui/Dialog.vue'
import RestorePreview from './RestorePreview.vue'

const { writing, thinking, busy, jobs } = workspace()
const blocked = computed(
  () =>
    writing.value ||
    thinking.value ||
    !!busy.value.length ||
    jobs.value.some((job) => job.state === 'running'),
)
const file = ref<HTMLInputElement>()
const preview = ref<Preview>()
const filename = ref('')
const working = ref(false)
const saved = ref('')
const failure = ref('')
const restored = ref(false)
const restart = ref(false)
const api = desktop.backups
let mounted = true
onBeforeUnmount(() => {
  mounted = false
  if (!working.value && !restored.value) discard()
})
function discard() {
  const token = preview.value?.token
  preview.value = undefined
  if (token) void api.cancel(token, {}).catch(() => {})
}
function message(error: unknown) {
  switch (error) {
    case 'invalid':
      return tr('backupInvalid')
    case 'version':
      return tr('backupVersion')
    case 'preferences':
      return tr('backupPreferences')
    case 'size':
      return tr('backupSize')
    case 'busy':
      return tr('backupBusy')
    case 'changed':
      return tr('backupChanged')
    case 'recovery':
      return tr('backupRecovery')
    default:
      return tr('backupStorage')
  }
}
async function perform(action: () => Promise<void>) {
  if (working.value) return
  failure.value = ''
  working.value = true
  try {
    await action()
  } catch (error) {
    failure.value = message(error)
    if (error === 'recovery') restart.value = true
  } finally {
    working.value = false
  }
}
function save() {
  saved.value = ''
  return perform(async () => {
    saved.value = await api.export(collect(localStorage))
  })
}
function select() {
  const selected = file.value?.files?.[0]
  if (!selected || !file.value) return
  file.value.value = ''
  saved.value = ''
  filename.value = selected.name
  return perform(async () => {
    if (selected.size > 64 * 1024 * 1024) throw 'size'
    preview.value = await api.inspect(await selected.arrayBuffer())
    if (!mounted) discard()
  })
}
function apply() {
  const token = preview.value?.token
  if (!token || working.value || blocked.value) return
  return perform(async () => {
    writing.value = true
    try {
      saved.value = await restore(api, localStorage, token)
      restored.value = true
    } catch (error) {
      if (error !== 'recovery') {
        writing.value = false
        discard()
      }
      throw error
    }
  })
}
function close() {
  if (working.value) return
  if (restored.value || restart.value) location.reload()
  else discard()
}
</script>

<template>
  <h3 class="pref-section">{{ tr('backupTitle') }}</h3>
  <div class="pref-group">
    <div class="setting line">
      <span class="pref-icon"><Download :size="18" /></span>
      <div class="grow">
        <b>{{ tr('backupLocal') }}</b>
        <small>{{ tr('backupScope') }}</small>
      </div>
      <Button :disabled="working || writing" @click="save">{{ tr('backupExport') }}</Button>
    </div>
    <div class="setting line">
      <span class="pref-icon"><Upload :size="18" /></span>
      <div class="grow">
        <b>{{ tr('backupImport') }}</b>
        <small>{{ blocked ? tr('backupBusy') : tr('backupMove') }}</small>
      </div>
      <input ref="file" type="file" accept=".umi" hidden @change="select" />
      <Button :disabled="working || blocked" @click="file?.click()">{{
        tr('backupChoose')
      }}</Button>
    </div>
  </div>
  <p class="pref-note">{{ tr('backupPrivacy') }}</p>
  <button class="pref-route" :disabled="working" @click="perform(api.reveal)">
    <FolderOpen :size="15" />{{ tr('backupFolder') }}
  </button>
  <small role="status" v-if="working && !preview">{{ tr('backupWorking') }}</small>
  <small role="status" v-if="saved && !preview">{{ tr('backupSaved') }} {{ saved }}</small>
  <small class="danger" role="alert" v-if="failure && !preview">{{ failure }}</small>
  <RestorePreview
    v-if="preview && !restored && !restart"
    :key="preview.token"
    :preview="preview"
    :filename="filename"
    :working="working"
    :blocked="blocked"
    @confirm="apply"
    @close="close"
  />
  <Dialog
    v-else-if="restored || restart"
    :title="restored ? tr('backupDone') : tr('backupIncomplete')"
    :error="failure"
    @close="close"
  >
    <div v-if="restored" class="dbody">
      <p>{{ tr('backupDoneInfo') }}</p>
      <small>{{ saved }}</small>
    </div>
    <footer class="dfoot">
      <Button variant="primary" @click="close">{{ tr('backupReload') }}</Button>
    </footer>
  </Dialog>
</template>
<style scoped>
input[hidden] {
  display: none;
}
</style>
