<script setup lang="ts">
import { CircleDashed, CircleDot, Clock3, CircleCheck } from '@lucide/vue'
import { states, statuses, type Status } from '../domain'
defineProps<{ status: Status; size?: number; compact?: boolean }>()
const icons = { mine: CircleDot, active: CircleDashed, waiting: Clock3, done: CircleCheck }
</script>
<template>
  <component v-if="compact" :is="icons[status]" :size="size || 14" class="i" aria-hidden="true" />
  <span v-else class="s" :class="'s' + statuses.indexOf(status)"
    ><component :is="icons[status]" :size="size || 15" class="i" aria-hidden="true" />{{
      states[status]
    }}</span
  >
</template>
