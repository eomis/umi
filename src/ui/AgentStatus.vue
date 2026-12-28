<script setup lang="ts">
import { Check, CircleAlert, Clock3, LoaderCircle } from '@lucide/vue'
const icons = { running: LoaderCircle, waiting: Clock3, done: Check, failed: CircleAlert }
defineProps<{ state: keyof typeof icons; label: string }>()
</script>
<template>
  <span
    data-slot="agent-status"
    :data-state="state"
    class="tw:inline-flex tw:min-w-0 tw:items-center tw:gap-1.5 tw:text-xs tw:font-medium tw:text-muted-foreground tw:data-[state=failed]:text-destructive"
  >
    <component
      :is="icons[state]"
      :size="13"
      aria-hidden="true"
      :class="{ 'tw:motion-safe:animate-spin': state === 'running' }"
    />
    {{ label }}
  </span>
</template>
