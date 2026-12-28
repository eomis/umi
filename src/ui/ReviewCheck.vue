<script setup lang="ts">
defineProps<{ disabled?: boolean }>()
const checked = defineModel<boolean>({ default: false })
</script>
<template>
  <label class="check"
    ><input type="checkbox" v-model="checked" :disabled="disabled" /><span><slot /></span
  ></label>
</template>
<style scoped>
label {
  display: flex;
  align-items: baseline;
  gap: 8px;
  margin: 10px 0;
  overflow-wrap: anywhere;
  font-size: 14px;
}
input[type='checkbox'] {
  width: 16px;
  height: 16px;
  flex: none;
  accent-color: var(--ink);
}
input:focus-visible {
  outline: 2px solid var(--focus);
  outline-offset: 3px;
}
input:disabled + span {
  color: var(--muted);
}
</style>
