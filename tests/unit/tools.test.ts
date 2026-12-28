import { it, expect } from 'vitest'
import {
  createAction,
  grantCreate,
  grantsForSave,
  noGrants,
  permitted,
  skillAgents,
  toolError,
} from '../../src/tools'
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
    { agent: 'umi', model: 'local', role: '' },
    { agent: 'Editor', model: 'local', role: 'Revise' },
  ])
  expect(toolError('unexpected service detail')).not.toContain('unexpected')
})

it('allows only new files for a proposal and preserves existing grants', () => {
  const initial = noGrants()
  const allowed = grantCreate(initial, ' /work/notes ')
  expect(allowed).toEqual({ ...initial, root: '/work/notes', create: true })
  const existing = {
    ...initial,
    read: true,
    root: '/work/read',
    endpoint: 'http://127.0.0.1:8765/mcp',
    allow: ['echo'],
  }
  expect(grantCreate(existing, '/other')).toEqual({ ...existing, create: true })
  expect(existing.create).toBe(false)
})
it('preserves the exact source, path, and body when preparing a file', () => {
  const proposal = { path: 'a draft.md', body: 'line 1\n line 2\n', source: 4 }
  expect(createAction(proposal)).toMatchObject({ kind: 'create', ...proposal })
  expect(createAction({ path: 'manual.md', body: 'x' }).kind).toBe('create')
})
