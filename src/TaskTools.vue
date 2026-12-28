<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from 'vue'
import { formatTime, taskNumber, type Task } from './domain'
import { tr } from './i18n'
import { desktop } from './native'
import { workspace } from './workspace'
import { sources, workers } from './prefs'
import ToolsSettings from './ToolsSettings.vue'
import ToolOutput from './ui/ToolOutput.vue'
import Dialog from './ui/Dialog.vue'
import {
  createAction,
  permitted,
  runLabels,
  skillAgents,
  toolError,
  toolLabels,
  type FileProposal,
  type CreatedFile,
  type Policy,
  type Preview,
  type ToolAction,
  type ToolKind,
  type ToolRun,
} from './tools'

const props = defineProps<{ task: Task; proposal?: FileProposal }>()
const { load } = workspace()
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
const settings = ref(false),
  created = ref<CreatedFile>(),
  copied = ref(false),
  notice = ref(''),
  loading = ref(true)
const result = ref<string>(),
  content = ref<HTMLElement>(),
  review = ref<HTMLElement>()
const actions = computed(() => (policy.value ? permitted(policy.value.grants) : []))
const agents = computed(() => skillAgents(sources.value, workers.value))
const closed = computed(() => props.task.archived || props.task.status === 'done')
const server = computed(() => kind.value === 'list' || kind.value === 'call')
let disposed = false

async function reset(next: Policy) {
  settings.value = false
  notice.value = ''
  copied.value = false
  policy.value = next
  name.value = next.grants.allow[0] ?? ''
  kind.value = actions.value[0]
  error.value = ''
  result.value = undefined
  args.value = '{}'
  if (props.proposal && !closed.value) {
    kind.value = 'create'
    path.value = props.proposal.path
    body.value = props.proposal.body
    if (!next.grants.create) settings.value = true
    else await prepare()
  }
}
function closeSettings() {
  if (props.proposal) emit('close')
  else settings.value = false
}
function close() {
  if (running.value && preview.value?.kind === 'create') return
  emit('close')
}
async function copy(value: string) {
  try {
    await navigator.clipboard.writeText(value)
    copied.value = true
    error.value = ''
  } catch {
    error.value = tr('copyFailedSelectTheTextAndCopy')
  }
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
    const next = await desktop.tool({ kind: 'policy' })
    if (!disposed) await reset(next)
  } catch (e) {
    error.value = toolError(e)
  }
  loading.value = false
  await refresh()
})
function build(): ToolAction | undefined {
  const target = path.value
  switch (kind.value) {
    case 'read':
    case 'count':
      return { kind: kind.value, path: target }
    case 'create':
      return createAction(props.proposal ?? { path: target, body: body.value })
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
  if (
    disposed ||
    busy.value ||
    closed.value ||
    !policy.value ||
    preview.value ||
    running.value ||
    created.value ||
    result.value !== undefined
  )
    return
  busy.value = true
  notice.value = ''
  copied.value = false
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
    if (
      disposed ||
      (props.proposal &&
        (request.kind !== 'create' ||
          request.source !== props.proposal.source ||
          request.details !== props.proposal.body))
    ) {
      await desktop.tool({ kind: 'cancel', id: request.id })
      if (!disposed) error.value = tr('toolStale')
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
    if (running.value) notice.value = tr('toolStopped')
    else if (props.proposal) emit('close')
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
  notice.value = ''
  error.value = ''
  try {
    const output = await desktop.tool({ kind: 'approve', id: request.id, ticket: request.ticket })
    if (preview.value === request) {
      if (typeof output === 'string') {
        if (request.kind === 'create') error.value = tr('toolStorage')
        else result.value = output
      } else if (output.kind === 'create') {
        created.value = output
      }
    }
  } catch (e) {
    if (preview.value === request) error.value = toolError(e)
    keepPreview = e === 'busy'
  } finally {
    if (preview.value === request) {
      running.value = false
      if (!keepPreview) preview.value = undefined
      if (created.value?.comment) await load()
      await refresh()
      top()
    }
  }
}
function toFile() {
  if (result.value === undefined) return
  copied.value = false
  body.value = result.value
  result.value = undefined
  kind.value = 'create'
  path.value = ''
}
watch(
  [() => props.proposal?.path, () => props.proposal?.source, () => props.proposal?.body],
  () => {
    if (!running.value && !created.value) emit('close')
  },
)
watch(
  () => props.task.revision,
  () => {
    if (preview.value && !running.value) void cancel()
  },
)
onBeforeUnmount(() => {
  disposed = true
  if (preview.value && !busy.value)
    void desktop.tool({ kind: 'cancel', id: preview.value.id }).catch(() => {})
})
</script>
<template>
  <ToolsSettings
    v-if="settings && policy"
    :initial="policy"
    :proposal="proposal"
    @saved="reset"
    @close="closeSettings"
  />
  <Dialog
    v-else
    :title="proposal ? tr('toolCreate') : tr('taskTools')"
    :error="error"
    @close="close"
  >
    <form @submit.prevent="prepare">
      <div class="dbody" ref="content">
        <small
          >{{ taskNumber(task.id) }} · {{ task.title
          }}<template v-if="proposal">
            · {{ tr('sourceComment') }} #{{ proposal.source }}</template
          ></small
        >
        <small v-if="notice" role="status">{{ notice }}</small>
        <template v-if="preview">
          <b ref="review" tabindex="-1">{{
            proposal ? tr('toolPreviewTitle') : tr(toolLabels[preview.kind])
          }}</b>
          <div class="target">{{ preview.target }}</div>
          <small v-if="server">{{ tr('toolTrust') }}</small>
          <small v-if="preview.kind === 'skill'">{{ tr('toolShare') }}</small>
          <small role="status">{{
            running
              ? preview.kind === 'create'
                ? tr('toolCreating')
                : tr('toolWaiting')
              : preview.kind === 'create'
                ? tr('toolFileConsent')
                : tr('toolConsent')
          }}</small>
          <pre v-if="preview.details || preview.kind === 'create'" dir="auto">{{
            preview.details
          }}</pre>
        </template>
        <template v-else-if="created">
          <b tabindex="-1" ref="review" role="status">{{ tr('toolCreated') }} {{ created.name }}</b>
          <div class="target">{{ created.path }}</div>
          <small v-if="created.comment"
            >{{ tr('toolReceiptSaved') }} #{{ created.comment }} · {{ tr('toolRunNumber') }} #{{
              created.run
            }}</small
          >
          <small v-else role="alert" class="danger">{{ tr('toolReceiptMissing') }}</small>
        </template>
        <template v-else-if="result !== undefined">
          <b tabindex="-1" ref="review" role="status">{{ tr('toolSucceeded') }}</b>
          <ToolOutput v-if="result" :result="result" :count="kind === 'count'" /><small v-else>{{
            tr('toolEmpty')
          }}</small>
        </template>
        <template v-else-if="proposal && !closed">
          <small v-if="!loading">{{ proposal.path }}</small>
        </template>
        <template v-else-if="!closed && policy">
          <div class="line">
            <small class="grow">{{ actions.length ? tr('toolIntro') : tr('toolOff') }}</small>
            <button type="button" class="btn" :disabled="busy" @click="settings = true">
              {{ tr('toolPermissions') }}
            </button>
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
        <details v-if="!preview && !proposal && history.length">
          <summary>{{ tr('toolHistory') }}</summary>
          <article v-for="run in history" :key="run.id">
            <b
              >#{{ run.id }} · {{ tr(toolLabels[run.kind]) }} ·
              {{ run.reason === 'stopped' ? tr('toolWaitStopped') : tr(runLabels[run.state]) }}</b
            >
            <small
              >{{ formatTime(run.updated)
              }}<template v-if="run.target"> · {{ run.target }}</template></small
            >
            <small v-if="run.reason && run.reason !== 'stopped'" class="danger">{{
              toolError(run.reason)
            }}</small>
          </article>
        </details>
      </div>
      <footer class="dfoot">
        <template v-if="preview">
          <button
            v-if="!running || preview.kind !== 'create'"
            type="button"
            class="btn"
            :disabled="busy"
            @click="cancel"
          >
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
        <template v-else-if="created">
          <button type="button" class="btn" @click="copy(created.path)">
            {{ copied ? tr('toolCopied') : tr('toolCopyPath') }}
          </button>
          <button type="button" class="primary" @click="close">{{ tr('close') }}</button>
        </template>
        <template v-else-if="result !== undefined">
          <button type="button" v-if="result" class="btn" @click="copy(result)">
            {{ copied ? tr('toolCopied') : tr('copy') }}
          </button>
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
            v-if="kind && !closed && !loading"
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
  font: inherit;
  line-height: 1.6;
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
