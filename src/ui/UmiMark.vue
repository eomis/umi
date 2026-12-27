<script setup lang="ts">
import './umi-motion.css'
import type { Motion } from '../activity'
withDefaults(defineProps<{ motion?: Motion; size?: number; alt?: string; wordmark?: boolean }>(), {
  size: 40,
  alt: 'UMI',
})
</script>
<template>
  <svg
    v-if="motion"
    :key="motion"
    class="umi-mark umi-cat"
    :class="'umi-' + motion"
    :data-motion="motion"
    :width="size"
    :height="size"
    viewBox="0 0 120 120"
    :role="alt ? 'img' : undefined"
    :aria-label="alt || undefined"
    :aria-hidden="!alt"
  >
    <g class="umi-skull">
      <path
        fill="#19191a"
        d="M5 73C5 62 11 54 14 48C16 43 13 21 19 17C24 13 37 25 43 30C53 27 65 25 76 26C82 20 93 8 98 11C104 14 101 35 104 42C108 51 115 60 115 74C115 93 95 104 62 106C29 108 5 99 5 73Z"
      />
      <g class="umi-gaze">
        <g class="umi-lids">
          <g fill="#fffefb">
            <circle cx="49" cy="62" r="6.7" />
            <circle cx="79" cy="60.5" r="6.7" />
          </g>
        </g>
      </g>
    </g>
  </svg>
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
</style>
