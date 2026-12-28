<script setup lang="ts">
// Adapted from shadcn-vue's New York Input. See public/shadcn-vue-LICENSE.txt.
import type { HTMLAttributes } from 'vue'
import { cn } from '@/lib/utils'

const props = defineProps<{ class?: HTMLAttributes['class'] }>()
const model = defineModel<string>()
</script>
<template>
  <input
    v-model="model"
    data-slot="input"
    :class="
      cn(
        'tw:w-full tw:min-w-0 tw:rounded-control tw:border-input tw:bg-background tw:text-foreground tw:placeholder:text-muted-foreground tw:disabled:cursor-not-allowed',
        props.class,
      )
    "
  />
</template>
