<script setup lang="ts">
import SoftFace from './SoftFace.vue'
import type { Motion } from './soft'
withDefaults(
  defineProps<{
    motion?: Motion
    size?: number
    alt?: string
    wordmark?: boolean
    interactive?: boolean
  }>(),
  { size: 40, alt: 'umi' },
)
</script>
<template>
  <SoftFace v-if="motion" :motion :size :alt :interactive />
  <img
    v-else
    class="umi-mark"
    :src="wordmark ? '/umi-logo.svg' : size <= 24 ? '/umi-mark-compact.svg' : '/umi-mark.svg'"
    :width="wordmark ? Math.round((size * 363) / 120) : size"
    :height="size"
    :alt="alt"
    draggable="false"
  />
</template>
<style>
.umi-mark {
  flex: none;
  display: block;
  -webkit-user-drag: none;
}
.chat-identity .umi-soft {
  pointer-events: auto;
}
</style>
