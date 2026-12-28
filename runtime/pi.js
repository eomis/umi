// Only JSON crosses this boundary. No Node builtins, credentials, database or network.
import { runAgentLoop } from '@earendil-works/pi-agent-core'
import { createAssistantMessageEventStream } from '@earendil-works/pi-ai'
import { int, obj, str } from '@earendil-works/pi-schema'

globalThis.performance ??= { now: () => Date.now() }
globalThis.structuredClone ??= (value) => JSON.parse(JSON.stringify(value))

// Each host step resumes the preceding request and waits for the next event.
let deliver, resume
function exchange(request) {
  return new Promise((resolve) => {
    resume = resolve
    deliver(JSON.stringify(request))
  })
}
const inspect = {
  name: 'read_task',
  label: '查阅事项',
  description: '读取一个候选事项',
  parameters: obj({ task: int({ minimum: 1 }) }, { additionalProperties: false }),
  async execute(_id, { task }) {
    const detail = await exchange({ op: 'read_task', task })
    return { content: [{ type: 'text', text: detail }], details: { task } }
  },
}
let local = []
let sequence = 0
function fileTool(name) {
  return {
    name,
    label: name,
    description: 'Read-only local context',
    parameters: obj(
      { path: str(), query: str(), offset: int({ minimum: 0 }) },
      { additionalProperties: false },
    ),
    async execute(_id, args) {
      const text = await exchange({ op: 'local', name, ...args })
      return { content: [{ type: 'text', text }], details: { name } }
    },
  }
}
const model = { api: 'umi', id: 'selected', provider: 'umi' }
const usage = {
  input: 0,
  output: 0,
  cacheRead: 0,
  cacheWrite: 0,
  totalTokens: 0,
  cost: { input: 0, output: 0, cacheRead: 0, cacheWrite: 0, total: 0 },
}

// The host handles auth and the selected transport. Adapt JSON-only providers to
// Pi AI messages so even CLIs without native function calling use the same loop.
async function streamFn(_, context) {
  const last = context.messages.at(-1)
  if (last.role === 'toolResult' && last.isError) throw Error('tool failed')
  const raw = await exchange({ op: 'infer' })
  const plan = JSON.parse(raw)
  const inspectTask = plan.action === 'inspect'
  const tool = inspectTask || local.includes(plan.action)
  const args = inspectTask
    ? { task: plan.task }
    : { path: plan.path ?? '~', query: plan.query ?? '', offset: plan.offset ?? 0 }
  const message = {
    ...model,
    model: model.id,
    role: 'assistant',
    timestamp: Date.now(),
    usage,
    stopReason: tool ? 'toolUse' : 'stop',
    content: tool
      ? [
          {
            type: 'toolCall',
            id: 'tool-' + ++sequence,
            name: inspectTask ? inspect.name : plan.action,
            arguments: args,
          },
        ]
      : [{ type: 'text', text: raw }],
  }
  const stream = createAssistantMessageEventStream()
  stream.push({ type: 'start', partial: message })
  stream.push({ type: 'done', reason: message.stopReason, message })
  stream.end()
  return stream
}
async function start(input) {
  local = input.local ?? []
  const tools = input.worker ? [] : [inspect, ...local.map(fileTool)]
  let turns = 0
  await runAgentLoop(
    [{ role: 'user', content: input.text, timestamp: Date.now() }],
    { messages: [], tools },
    {
      model,
      convertToLlm: (messages) => messages,
      toolExecution: 'sequential',
      finishTurn({ toolResults }) {
        if (++turns > input.turns || toolResults.some((t) => t.isError)) throw Error('invalid turn')
        if (turns === input.turns || !toolResults.length) return { action: 'end' }
      },
    },
    () => {},
    undefined,
    streamFn,
  )
}
globalThis.step = (raw) =>
  new Promise((resolve) => {
    deliver = resolve
    if (resume) resume(raw)
    else
      start(JSON.parse(raw)).then(
        () => deliver('{"op":"finish"}'),
        () => deliver('{"op":"error"}'),
      )
  })
