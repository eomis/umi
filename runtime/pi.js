// Only JSON crosses this boundary. No Node builtins, credentials, database or network.
import { runAgentLoop } from '@earendil-works/pi-agent-core'
import { createAssistantMessageEventStream } from '@earendil-works/pi-ai'
import { int, obj } from '@earendil-works/pi-schema'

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
  const tool = plan.action === 'inspect'
  const message = {
    ...model,
    model: model.id,
    role: 'assistant',
    timestamp: Date.now(),
    usage,
    stopReason: tool ? 'toolUse' : 'stop',
    content: tool
      ? [{ type: 'toolCall', id: 'inspect-1', name: inspect.name, arguments: { task: plan.task } }]
      : [{ type: 'text', text: raw }],
  }
  const stream = createAssistantMessageEventStream()
  stream.push({ type: 'start', partial: message })
  stream.push({ type: 'done', reason: message.stopReason, message })
  stream.end()
  return stream
}
async function start(input) {
  const tools = input.worker ? [] : [inspect]
  let turns = 0
  await runAgentLoop(
    [{ role: 'user', content: input.text, timestamp: Date.now() }],
    { messages: [], tools },
    {
      model,
      convertToLlm: (messages) => messages,
      toolExecution: 'sequential',
      finishTurn({ toolResults }) {
        if (++turns > 2 || toolResults.some((t) => t.isError)) throw Error('invalid turn')
        if (turns === 2 || !toolResults.length) return { action: 'end' }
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
