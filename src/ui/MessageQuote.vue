<script setup lang="ts">
import { Reply } from '@lucide/vue'
import { tr } from '../i18n'
import { profile } from '../prefs'
defineProps<{ assistant: boolean; text: string; time?: string }>()
</script>
<template>
  <button type="button" class="message-quote" :title="tr('jumpToOriginal')">
    <span class="who"
      ><Reply :size="13" />{{ assistant ? 'umi' : profile === '我' ? tr('me') : profile
      }}<time v-if="time">{{ time }}</time></span
    >
    <span class="excerpt">{{ text }}</span>
  </button>
</template>
<style scoped>
.message-quote {
  display: flex;
  flex-direction: column;
  align-items: stretch;
  justify-content: center;
  flex: 1;
  min-width: 0;
  gap: 3px;
  position: relative;
  padding: 9px 14px 9px 21px;
  text-align: left;
  color: var(--secondary);
  font-size: 13px;
  line-height: 1.5;
  border-radius: 14px;
}
.message-quote:before {
  position: absolute;
  content: '';
  inset: 11px auto 11px 10px;
  width: 3px;
  border-radius: 4px;
  background: var(--faint);
}
.who {
  display: flex;
  align-items: center;
  gap: 5px;
  color: var(--ink);
  font-size: 12px;
  font-weight: 600;
  overflow-wrap: anywhere;
}
.who time {
  font-weight: 400;
  color: var(--muted);
  font-size: 11.5px;
  margin-left: 3px;
}
.excerpt {
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
  overflow-wrap: anywhere;
}
.quote-history {
  width: 100%;
  max-width: min(100%, 430px);
  background: color-mix(in srgb, var(--sheet) 64%, transparent);
}
.message-quote:hover {
  background: var(--hover);
}
.message-quote:hover:before {
  background: var(--ink);
}
</style>
