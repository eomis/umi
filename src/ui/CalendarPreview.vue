<script setup lang="ts">
defineProps<{ events: readonly { day: string; time: string; title: string }[] }>()
</script>
<template>
  <div v-for="(event, i) in events" :key="i" class="event-preview">
    <time dir="ltr" :datetime="event.day + 'T' + event.time">{{ event.day }} {{ event.time }}</time>
    <span dir="auto">{{ event.title }}</span>
  </div>
</template>
<style scoped>
.event-preview {
  display: flex;
  align-items: baseline;
  gap: 16px;
  border-top: 1px solid var(--line);
  padding: 10px 0;
  font-size: 14px;
}
.event-preview time {
  font-variant-numeric: tabular-nums;
  color: var(--muted);
  white-space: nowrap;
  font-size: 12px;
}
.event-preview span {
  overflow-wrap: anywhere;
  min-width: 0;
}
</style>
