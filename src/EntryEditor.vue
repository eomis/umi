<script setup lang="ts">
import { tr, label } from './i18n'
import { ref } from 'vue'
import { Link2 } from '@lucide/vue'
import { workspace } from './workspace'
import { dayKey, type Material, type CalendarEntry } from './domain'
import Dialog from './ui/Dialog.vue'
const props = defineProps<{
  kind: 'date' | 'document'
  entry?: Material | CalendarEntry
  task: number | null
}>()
const emit = defineEmits<{ close: []; open: [id: number] }>()
const { change, writing, error, data } = workspace()
const schedule = props.kind === 'date',
  original = props.entry && 'day' in props.entry ? props.entry : undefined
const title = ref(props.entry?.title || ''),
  day = ref(original?.day || dayKey(new Date())),
  time = ref(original?.time || '14:00'),
  task = ref(props.entry?.task ?? props.task),
  category = ref(props.entry?.kind || (schedule ? '日程' : '文档')),
  body = ref(''),
  confirm = ref(false)
async function save(remove = false) {
  if (remove && !confirm.value) {
    confirm.value = true
    return
  }
  const base = { title: title.value.trim(), category: category.value, task: task.value }
  const id = await change(
    remove && original
      ? { kind: 'remove', entity: 'date', id: original.id }
      : schedule
        ? { kind: 'date', ...base, id: original?.id || undefined, day: day.value, time: time.value }
        : { kind: 'document', ...base, body: body.value },
  )
  if (id !== undefined) emit('close')
}
</script>
<template>
  <Dialog
    v-if="entry && 'body' in entry"
    :title="entry.title"
    class="preview"
    @close="emit('close')"
  >
    <div class="dbody">
      <small>{{ label(entry.kind) }}</small>
      <p class="paper">{{ entry.body }}</p>
    </div>
    <footer v-if="entry.task" class="dfoot">
      <button class="btn" @click="emit('open', entry.task)">
        <Link2 />{{ data.tasks.find((t) => t.id === entry?.task)?.title }}
      </button>
    </footer>
  </Dialog>
  <Dialog
    v-else
    :title="schedule ? (original?.id ? tr('editEvent') : tr('newEvent')) : tr('addFile')"
    :error="error"
    @close="emit('close')"
  >
    <form @submit.prevent="save()">
      <div class="dbody">
        <label
          >{{ schedule ? tr('event') : tr('fileName')
          }}<input
            v-model="title"
            :placeholder="schedule ? tr('fridayReview') : tr('giveThisFileAName')"
            autofocus
            required
            maxlength="140"
        /></label>
        <div v-if="schedule" class="line">
          <label>{{ tr('date') }}<input type="date" v-model="day" required /></label
          ><label>{{ tr('time') }}<input type="time" v-model="time" required /></label>
        </div>
        <label v-else
          >{{ tr('content')
          }}<textarea
            v-model="body"
            required
            rows="6"
            maxlength="32000"
            :placeholder="tr('pasteTextOrALink')"
          />
        </label>
        <label
          >{{ tr('type')
          }}<select v-model="category">
            <option
              v-for="k in schedule
                ? ['日程', '提醒', '截止', '跟进']
                : ['文档', '表格', '网页', '笔记']"
              :key="k"
              :value="k"
            >
              {{ label(k) }}
            </option>
          </select></label
        >
        <label
          >{{ tr('linkTask')
          }}<select v-model="task">
            <option :value="null">{{ tr('none') }}</option>
            <option
              v-for="t in data.tasks.filter((t) => !t.archived || t.id === task)"
              :key="t.id"
              :value="t.id"
            >
              {{ t.title }}
            </option>
          </select></label
        >
        <small v-if="schedule && category !== '日程'">{{ tr('appearsInUpdatesWhenDue') }}</small>
      </div>
      <footer class="dfoot">
        <button
          type="button"
          v-if="original?.id"
          class="ghost danger"
          :disabled="writing"
          @click="save(true)"
        >
          {{ confirm ? tr('confirmDeletion') : tr('deleteEvent') }}</button><span class="grow" />
        <button type="button" class="btn" @click="emit('close')">{{ tr('cancel') }}</button><button
          type="submit"
          class="primary"
          :disabled="writing || !title.trim() || (!schedule && !body.trim())"
        >
          {{ tr('save') }}
        </button>
      </footer>
    </form>
  </Dialog>
</template>
