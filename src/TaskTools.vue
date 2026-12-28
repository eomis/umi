<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { formatTime, taskNumber, type Task } from './domain'
import { tr } from './i18n'
import { desktop } from './native'
import { sources, workers } from './prefs'
import ToolsSettings from './ToolsSettings.vue'
import Dialog from './ui/Dialog.vue'
import {
  permitted,
  runLabels,
  skillAgents,
  toolError,
  toolLabels,
  type Policy,
  type Preview,
  type ToolAction,
  type ToolKind,
  type ToolRun,
} from './tools'

const props = defineProps<{ task: Task }>()
const emit = defineEmits<{ close: [] }>()
const policy = ref<Policy>(),
  kind = ref<ToolKind>(),
  path = ref(''),
  body = ref(''),
  skillPath = ref('SKILL.md'),
  input = ref('')
const name = ref(''),
  args = ref('{}'),
  agent = ref(0)
const preview = ref<Preview>(),
  running = ref(false),
  busy = ref(false),
  error = ref(''),
  history = ref<ToolRun[]>([])
const result = ref<string>(),
  content = ref<HTMLElement>(),
  review = ref<HTMLElement>()
const actions = computed(() => (policy.value ? permitted(policy.value.grants) : []))
const agents = computed(() => skillAgents(sources.value, workers.value))
const closed = computed(() => props.task.archived || props.task.status === 'done')
const server = computed(() => kind.value === 'list' || kind.value === 'call')
let disposed = false

function reset(next: Policy) {
  policy.value = next
  name.value = next.grants.allow[0] ?? ''
  kind.value = actions.value[0]
  error.value = ''
  result.value = undefined
  args.value = '{}'
}
async function refresh() {
  try {
    history.value = await desktop.tool({ kind: 'history', task: props.task.id })
  } catch (e) {
    error.value = toolError(e)
  }
}
onMounted(async () => {
  try {
    reset(await desktop.tool({ kind: 'policy' }))
  } catch (e) {
    error.value = toolError(e)
  }
  await refresh()
})
function build(): ToolAction | undefined {
  const target = path.value
  switch (kind.value) {
    case 'read':
    case 'count':
      return { kind: kind.value, path: target }
    case 'create':
      return { kind: 'create', path: target, body: body.value }
    case 'skill': {
      const selected = agents.value[agent.value]
      if (selected) return { kind: 'skill', path: skillPath.value, input: input.value, ...selected }
      return
    }
    case 'list':
      return { kind: 'list' }
    case 'call':
      return { kind: 'call', name: name.value, arguments: JSON.parse(args.value) }
  }
}
function top() {
  void nextTick(() => {
    content.value?.scrollTo(0, 0)
    review.value?.focus()
  })
}
async function prepare() {
  if (busy.value || closed.value || !policy.value || preview.value) return
  busy.value = true
  error.value = ''
  result.value = undefined
  try {
    const action = build()
    if (!action) return
    const request = await desktop.tool({
      kind: 'preview',
      task: props.task.id,
      revision: props.task.revision,
      policy: policy.value.revision,
      action,
    })
    if (disposed) {
      await desktop.tool({ kind: 'cancel', id: request.id })
      return
    }
    preview.value = request
    top()
  } catch (e) {
    error.value = e instanceof SyntaxError ? tr('toolJson') : toolError(e)
  } finally {
    busy.value = false
  }
}
async function cancel() {
  const request = preview.value
  if (!request || busy.value) return
  busy.value = true
  try {
    await desktop.tool({ kind: 'cancel', id: request.id })
    if (running.value) error.value = tr('toolCancelled')
  } catch (e) {
    error.value = toolError(e)
  } finally {
    preview.value = undefined
    running.value = false
    busy.value = false
    await refresh()
    top()
  }
}
async function approve() {
  const request = preview.value
  if (!request || busy.value || running.value || closed.value) return
  let keepPreview = false
  running.value = true
  error.value = ''
  try {
    const output = await desktop.tool({ kind: 'approve', id: request.id, ticket: request.ticket })
    if (preview.value === request) result.value = output
  } catch (e) {
    if (preview.value === request) error.value = toolError(e)
    keepPreview = e === 'busy'
  } finally {
    if (preview.value === request) {
      running.value = false
      if (!keepPreview) preview.value = undefined
      await refresh()
      top()
    }
  }
}
function toFile() {
  if (result.value === undefined) return
  body.value = result.value
  result.value = undefined
  kind.value = 'create'
  path.value = ''
}
watch(
  () => props.task.revision,
  () => {
    if (preview.value) void cancel()
  },
)
onBeforeUnmount(() => {
  disposed = true
  if (preview.value && !busy.value)
    void desktop.tool({ kind: 'cancel', id: preview.value.id }).catch(() => {})
})
</script>
<template>
  <Dialog :title="tr('taskTools')" :error="error" @close="emit('close')">
    <form @submit.prevent="prepare">
      <div class="dbody" ref="content">
        <small>{{ taskNumber(task.id) }} · {{ task.title }}</small>
        <template v-if="preview">
          <b ref="review" tabindex="-1">{{ tr(toolLabels[preview.kind]) }}</b>
          <div class="target">{{ preview.target }}</div>
          <small v-if="server">{{ tr('toolTrust') }}</small>
          <small v-if="preview.kind === 'skill'">{{ tr('toolShare') }}</small>
          <small role="status">{{ running ? tr('toolWaiting') : tr('toolConsent') }}</small>
          <pre v-if="preview.details" dir="auto">{{ preview.details }}</pre>
        </template>
        <template v-else-if="result !== undefined">
          <b tabindex="-1" ref="review" role="status">{{ tr('toolSucceeded') }}</b>
          <small v-if="kind === 'count'">{{
            tr(result.trim().split(/\s+/).length === 3 ? 'toolCounts' : 'toolLines')
          }}</small>
          <pre v-if="result" dir="auto">{{ result }}</pre>
          <small>{{ tr('toolPrivate') }}</small>
        </template>
        <template v-else-if="!closed && policy">
          <div class="line">
            <small class="grow">{{ actions.length ? tr('toolIntro') : tr('toolOff') }}</small>
            <ToolsSettings @saved="reset" />
          </div>
          <template v-if="kind">
            <label
              >{{ tr('action')
              }}<select v-model="kind" :disabled="busy">
                <option v-for="option in actions" :key="option" :value="option">
                  {{ tr(toolLabels[option]) }}
                </option>
              </select></label
            >
            <small>{{ server ? policy.grants.endpoint : policy.grants.root }}</small>
            <label v-if="!server && kind !== 'skill'"
              >{{ tr('toolPath') }}
              <input required maxlength="512" v-model="path" placeholder="notes/report.md" />
            </label>
            <label v-if="kind === 'create'"
              >{{ tr('toolBody') }}<textarea required rows="5" maxlength="32768" v-model="body" />
            </label>
            <template v-if="kind === 'skill'">
              <label
                >{{ tr('toolSkillPath')
                }}<input
                  required
                  maxlength="512"
                  v-model="skillPath"
                  placeholder="summary/SKILL.md"
              /></label>
              <label v-if="agents.length"
                >{{ tr('toolAgent')
                }}<select v-model="agent">
                  <option v-for="(a, i) in agents" :key="i" :value="i">
                    {{ a.agent }} · {{ a.model }}
                  </option>
                </select></label
              >
              <small v-else>{{ tr('toolNoAgent') }}</small>
              <label
                >{{ tr('toolInput')
                }}<textarea required rows="3" maxlength="32768" v-model="input" />
              </label>
              <small>{{ tr('toolLoadNote') }}</small>
            </template>
            <template v-if="kind === 'call'">
              <label
                >{{ tr('toolName')
                }}<select v-model="name">
                  <option v-for="allowed in policy.grants.allow" :key="allowed">
                    {{ allowed }}
                  </option>
                </select></label
              >
              <label
                >{{ tr('toolArgs')
                }}<textarea v-model="args" required rows="4" maxlength="32768" spellcheck="false" />
              </label>
            </template>
            <small v-if="!server">{{ tr('toolLimits') }}</small>
          </template>
        </template>
        <small v-else-if="closed">{{ tr('toolClosed') }}</small>
        <details v-if="!preview && history.length">
          <summary>{{ tr('toolHistory') }}</summary>
          <article v-for="run in history" :key="run.id">
            <b>{{ tr(toolLabels[run.kind]) }} · {{ tr(runLabels[run.state]) }}</b>
            <small>{{ formatTime(run.updated) }} · {{ run.target }}</small>
            <small v-if="run.reason" class="danger">{{ toolError(run.reason) }}</small>
            <small v-if="run.digest">{{ run.bytes }} B · SHA-256 {{ run.digest }}</small>
          </article>
        </details>
      </div>
      <footer class="dfoot">
        <template v-if="preview">
          <button type="button" class="btn" :disabled="busy" @click="cancel">
            {{ running ? tr('toolStop') : tr('cancel') }}
          </button>
          <button
            type="button"
            class="primary"
            v-if="!running"
            :disabled="busy || closed"
            @click="approve"
          >
            {{ tr('toolApprove') }}
          </button>
        </template>
        <template v-else-if="result !== undefined">
          <button
            type="button"
            class="btn"
            v-if="result && policy?.grants.create && !closed"
            @click="toFile"
          >
            {{ tr('toolToFile') }}
          </button>
          <button type="button" class="primary" @click="result = undefined">
            {{ tr('back') }}
          </button>
        </template>
        <template v-else>
          <button type="button" class="btn" @click="emit('close')">{{ tr('close') }}</button>
          <button
            type="submit"
            v-if="kind && !closed"
            class="primary"
            :disabled="busy || (kind === 'skill' && !agents[agent])"
          >
            {{ kind === 'skill' ? tr('toolLoad') : tr('toolReview') }}
          </button>
        </template>
      </footer>
    </form>
  </Dialog>
</template>
<style scoped>
.target,
pre {
  font-size: 13px;
  user-select: text;
  overflow-wrap: anywhere;
}
pre {
  white-space: pre-wrap;
  padding: 12px;
  background: var(--soft);
  border-radius: var(--control-radius);
  margin: 0;
}
article {
  border-top: 1px solid var(--line);
  padding: 10px 0;
  font-size: 13px;
}
article small {
  display: block;
  user-select: text;
  color: var(--muted);
}
summary {
  cursor: pointer;
  color: var(--secondary);
  font-size: 13px;
}
</style>
