import { it, expect } from 'vitest'
import { grantsForSave, noGrants, permitted, skillAgents, toolError } from '../../src/tools'
import type { Worker } from '../../src/domain'

it('starts disabled, drops unused paths and distinguishes discovery from calling', () => {
  const grants = noGrants()
  expect(permitted(grants)).toEqual([])
  grants.root = '/example'
  grants.endpoint = 'http://127.0.0.1:8000/mcp'
  expect(permitted(grants)).toEqual(['list'])
  expect(grantsForSave(grants, ' echo, add,echo ')).toMatchObject({
    root: '',
    allow: ['echo', 'add'],
  })
  const next = grantsForSave({ ...grants, read: true }, 'echo')
  expect(permitted(next)).toEqual(['read', 'list', 'call'])
  expect(grantsForSave({ ...next, endpoint: '' }, 'echo').allow).toEqual([])
})
it('offers only local Ollama models and explicitly enabled, connected agents', () => {
  const provider = { type: 'ollama', model: 'local' } as const
  const other = { type: 'openai', base: 'https://example.invalid', model: 'remote' } as const
  const agent: Worker = { name: 'Editor', provider, prompt: 'Revise', enabled: true }
  const list = skillAgents(
    [provider, other],
    [
      agent,
      { ...agent, provider: other },
      { ...agent, enabled: false },
      { ...agent, provider: { ...provider, model: 'missing' } },
    ],
  )
  expect(list).toEqual([
    { agent: 'UMI', model: 'local', role: '' },
    { agent: 'Editor', model: 'local', role: 'Revise' },
  ])
  expect(toolError('unexpected service detail')).not.toContain('unexpected')
})
