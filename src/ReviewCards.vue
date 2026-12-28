<script setup lang="ts">
import { CircleDot, ChevronRight } from '@lucide/vue'
import { taskNumber, type ReviewItem } from './domain'
import { label, tr } from './i18n'
import { reviewDay } from './focus'

const props = defineProps<{ items: ReviewItem[]; today: string; historical?: boolean }>()
const emit = defineEmits<{ open: [id: number] }>()
function reasonText({ reason, date }: ReviewItem) {
  if (!date) return reason === 'pinned' ? tr('pinned') : tr('recent')
  const day =
    !props.historical && date.day === props.today
      ? tr('today')
      : reviewDay(new Date(date.day + 'T12:00'), props.today)
  const why = reason === 'overdue' ? tr('focusOverdue') : label(date.kind)
  return why + ' · ' + day + ' ' + date.time
}
</script>

<template>
  <div v-if="items.length" class="requests">
    <button
      v-for="item in items"
      :key="item.id"
      class="askLine"
      :data-task-id="item.id"
      @click="emit('open', item.id)"
    >
      <CircleDot class="i" :size="16" />
      <span class="grow">
        <b>{{ item.next || item.title }}</b>
        <small
          >{{ taskNumber(item.id)
          }}<template v-if="item.next && item.next !== item.title">
            · {{ item.title }}</template
          ></small
        >
      </span>
      <span
        class="at"
        :class="{ today: !historical && (item.reason === 'overdue' || item.date?.day === today) }"
        >{{ reasonText(item) }}</span
      >
      <ChevronRight class="i" :size="15" />
    </button>
    <slot />
  </div>
</template>
