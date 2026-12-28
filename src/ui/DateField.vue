<script setup lang="ts">
import { CalendarDays, Clock3 } from '@lucide/vue'
import { tr } from '../i18n'
defineOptions({ inheritAttrs: false })
defineProps<{ type: 'date' | 'time' | 'datetime-local' }>()
const model = defineModel<string>({ required: true })
</script>
<template>
  <span class="date-field">
    <input v-bind="$attrs" :type="type" v-model="model" aria-haspopup="dialog" />
    <span aria-hidden="true" class="value">
      {{ model.replace('T', ' ') || tr('now') }}
      <Clock3 v-if="type === 'time'" :size="15" /><CalendarDays v-else :size="15" />
    </span>
  </span>
</template>
<style scoped>
.date-field {
  display: grid;
  min-width: 0;
  position: relative;
  margin-top: 6px;
}
.date-field .value,
.date-field input {
  grid-area: 1/1;
  min-width: 0;
}
.date-field .value {
  align-items: center;
  display: flex;
  justify-content: space-between;
  gap: 10px;
  pointer-events: none;
  background: var(--sheet);
  color: var(--ink);
  font-size: 14px;
  font-weight: 400;
  font-variant-numeric: tabular-nums;
  border: 1px solid var(--control-line);
  border-radius: var(--control-radius);
  padding: 5px 11px;
}
.date-field svg {
  color: var(--muted);
}
.date-field:hover .value,
.date-field input:focus + .value {
  border-color: var(--line-strong);
}
:where(.job-time) .date-field {
  margin-top: 0;
}
:where(.job-time) .date-field .value {
  font-size: 12px;
  padding: 3px 8px;
}
.sheet .dbody .date-field input,
.date-field input {
  margin: 0;
  opacity: 0;
}
:root:not([data-umi-pointer]) .date-field input:focus-visible:not([aria-expanded='true']) {
  opacity: 1;
}
:root:not([data-umi-pointer]) .date-field input:focus-visible:not([aria-expanded='true']) + .value {
  visibility: hidden;
}
</style>
