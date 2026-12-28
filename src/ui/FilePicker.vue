<script setup lang="ts">
import { ref } from 'vue'
import Button from './Button.vue'

defineProps<{ caption: string; accept: string; filename: string; disabled: boolean }>()
const emit = defineEmits<{ pick: [file: File] }>()
const input = ref<HTMLInputElement>()
function choose() {
  const field = input.value
  const file = field?.files?.[0]
  if (!field || !file) return
  // Keep the visible name in the parent so the same file can be picked again.
  field.value = ''
  emit('pick', file)
}
</script>
<template>
  <div class="picker">
    <input
      ref="input"
      hidden
      type="file"
      :accept="accept"
      :disabled="disabled"
      :aria-label="caption"
      @change="choose"
    />
    <Button :disabled="disabled" @click="input?.click()">{{ caption }}</Button>
    <bdi v-if="filename" class="ell" :title="filename">{{ filename }}</bdi>
  </div>
</template>
<style scoped>
.picker {
  display: flex;
  align-items: center;
  gap: 12px;
  min-width: 0;
  flex-wrap: wrap;
}
.picker input {
  display: none;
}
.picker button {
  flex: none;
  max-width: 100%;
  white-space: normal;
}
.picker bdi {
  flex: 1 1 130px;
  font-size: 13px;
  color: var(--muted);
}
</style>
