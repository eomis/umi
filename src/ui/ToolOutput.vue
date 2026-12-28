<script setup lang="ts">
import { tr } from '../i18n'
defineProps<{ result: string; count?: boolean }>()
</script>
<template>
  <small v-if="count">{{
    tr(result.trim().split(/\s+/).length === 3 ? 'toolCounts' : 'toolLines')
  }}</small>
  <pre v-if="result" dir="auto">{{ result }}</pre>
  <small>{{ tr('toolPrivate') }}</small>
</template>
<style scoped>
pre {
  font-size: 13px;
  user-select: text;
  overflow-wrap: anywhere;
  white-space: pre-wrap;
  padding: 12px;
  background: var(--soft);
  border-radius: var(--control-radius);
  margin: 0;
}
</style>
