<script setup lang="ts">
import DateField from './ui/DateField.vue'
import { tr, label } from './i18n'
import { ref } from 'vue'
import { Link2 } from '@lucide/vue'
import { workspace } from './workspace'
import { dayKey, type Material, type CalendarEntry } from './domain'
import FilePicker from './ui/FilePicker.vue'
import Preview from './Preview.vue'
import { formats, readAttachment } from './library'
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
const image = ref<string>(),
  fileError = ref(''),
  loading = ref(false),
  filename = ref('')
const candidate = ref<{ name: string; content: Awaited<ReturnType<typeof readAttachment>> }>()
async function attach(file: File) {
  loading.value = true
  fileError.value = ''
  try {
    candidate.value = { name: file.name, content: await readAttachment(file) }
    if (!body.value && !image.value) replaceBody()
  } catch {
    fileError.value = tr('badAttachment')
  } finally {
    loading.value = false
  }
}
function replaceBody() {
  const file = candidate.value
  if (!file) return
  if (!title.value || title.value === filename.value.slice(0, 140))
    title.value = file.name.slice(0, 140)
  filename.value = file.name
  body.value = file.content.body
  category.value = file.content.category
  image.value = file.content.image
  candidate.value = undefined
}
async function save(remove = false) {
  if (candidate.value || loading.value || fileError.value) return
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
        : { kind: 'document', ...base, body: body.value, image: image.value },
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
      <Preview :entry="entry" :key="entry.id" />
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
          <label>{{ tr('date') }}<DateField type="date" v-model="day" required /></label
          ><label>{{ tr('time') }}<DateField type="time" v-model="time" required /></label>
        </div>
        <template v-else>
          <FilePicker
            :caption="tr('attachLocal')"
            :filename="filename"
            :accept="formats"
            :disabled="loading || writing || !!candidate"
            @pick="attach"
          />
          <div v-if="candidate" class="pending">
            <p role="alert">
              <bdi>{{ candidate.name }}</bdi> · {{ tr('replaceDraftHint') }}
            </p>
            <div class="line">
              <button type="button" class="btn" @click="candidate = undefined">
                {{ tr('keepDraftBody') }}
              </button>
              <button type="button" class="btn" @click="replaceBody">
                {{ tr('replaceDraftBody') }}
              </button>
            </div>
          </div>
          <small>{{ tr('attachmentHelp') }}</small>
          <div v-if="fileError" role="alert" class="error">
            {{ fileError }}
            <button type="button" class="ghost" @click="fileError = ''">
              {{ tr('dismissNote') }}
            </button>
          </div>
          <img
            v-if="image"
            :src="image"
            :alt="title"
            style="max-width: 100%; max-height: 180px; object-fit: contain"
          />
          <label v-else
            >{{ tr('content')
            }}<textarea
              v-model="body"
              required
              rows="6"
              maxlength="200000"
              :placeholder="tr('pasteTextOrALink')"
            />
          </label> </template
        ><label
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
          :disabled="
            !!candidate ||
            !!fileError ||
            loading ||
            writing ||
            !title.trim() ||
            (!schedule && !body.trim())
          "
        >
          {{ tr('save') }}
        </button>
      </footer>
    </form>
  </Dialog>
</template>

<style scoped>
.pending {
  padding: 12px 14px;
  background: var(--soft);
  border-radius: var(--control-radius);
  overflow-wrap: anywhere;
}
.pending p {
  margin: 0 0 8px;
}
.pending .line {
  flex-wrap: wrap;
  gap: 8px;
}
</style>
