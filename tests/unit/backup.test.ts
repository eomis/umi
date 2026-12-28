import { expect, it, vi } from 'vitest'
import { collect, recover, restore, type Preferences, type RestoreAPI } from '../../src/backup'

function setup() {
  const values = new Map([
    ['umi.chat', 'original'],
    ['umi.provider', 'local connection'],
    ['umi.sources', 'local sources'],
    ['umi.agents', 'private configuration'],
    ['umi.apiKey', 'never read'],
    ['umi.draft.1.private', 'never read'],
    ['umi.draft.2', 'Draft\n原文'],
    ['umi.name', '"Alex"'],
    ['molly.chat', 'legacy'],
    ['unrelated', 'test'],
  ])
  const storage: Storage = {
    get length() {
      return values.size
    },
    getItem: vi.fn((key: string) => values.get(key) ?? null),
    setItem: (key, value) => {
      values.set(key, value)
    },
    removeItem: (key) => {
      values.delete(key)
    },
    key: (i) => Array.from(values.keys())[i] ?? null,
    clear: () => {
      throw Error('Do not clear the origin')
    },
  }
  let journal: { token: string; preferences: Preferences } | null = null
  const backup = 'before-restore.umi'
  const next = { chat: 'restored', language: 'en', 'draft.1': 'new text', 'quote.1': '"quoted"' }
  const api: RestoreAPI = {
    prepare: vi.fn(async (token: string, preferences: Preferences) => {
      journal = { token, preferences }
      return { backup, preferences: next }
    }),
    commit: vi.fn(async () => {
      journal = null
    }),
    pending: async () => journal,
    cancel: vi.fn(async (token: string, preferences: Preferences) => {
      expect({ token, preferences }).toEqual(journal)
      journal = null
    }),
  }
  return { api, storage, values, next, backup }
}

it('copies only portable keys, preserves quotes and replaces old drafts', async () => {
  const { storage, api, next, backup } = setup()
  expect(collect(storage)).toEqual({ chat: 'original', name: '"Alex"', 'draft.2': 'Draft\n原文' })
  expect(storage.getItem).toHaveBeenCalledTimes(3)
  expect(storage.getItem).not.toHaveBeenCalledWith('umi.apiKey')
  expect(await restore(api, storage, 'verified')).toBe(backup)
  expect(collect(storage)).toEqual(next)
  expect(storage.getItem('umi.provider')).toBe('local connection')
  expect(storage.getItem('umi.agents')).toBe('private configuration')
  expect(storage.getItem('unrelated')).toBe('test')
  expect(api.commit).toHaveBeenCalledWith('verified', next)
})

it('rolls back a partial quota failure before touching SQL', async () => {
  const { api, storage } = setup()
  const before = collect(storage)
  const put = storage.setItem
  storage.setItem = (key, value) => {
    if (key === 'umi.language') throw Error('quota')
    put(key, value)
  }
  await expect(restore(api, storage, 'verified')).rejects.toBe('preferences')
  expect(collect(storage)).toEqual(before)
  expect(api.commit).not.toHaveBeenCalled()
  expect(await api.pending()).toBeNull()
})

it('keeps the guard on rollback failure and retries before starting the app', async () => {
  const { api, storage } = setup()
  const before = collect(storage)
  const put = storage.setItem
  storage.setItem = () => {
    throw Error('storage blocked')
  }
  await expect(restore(api, storage, 'verified')).rejects.toBe('recovery')
  expect(await api.pending()).not.toBeNull()
  storage.setItem = put
  expect(await recover(api, storage)).toBe(true)
  expect(await recover(api, storage)).toBe(false)
  expect(collect(storage)).toEqual(before)
})

it('preserves a draft changed while the safety backup was running', async () => {
  const { api, storage } = setup()
  const prepare = api.prepare
  api.prepare = async (token, prefs) => {
    storage.setItem('umi.chat', 'newer edit')
    return prepare(token, prefs)
  }
  await expect(restore(api, storage, 'verified')).rejects.toBe('changed')
  expect(collect(storage).chat).toBe('newer edit')
  expect(api.commit).not.toHaveBeenCalled()
  expect(await api.pending()).toBeNull()
})

it('undoes a failed SQL commit and recognizes a successful commit with lost response', async () => {
  const { api, storage, next, backup } = setup()
  const before = collect(storage)
  const commit = api.commit
  api.commit = async () => {
    throw 'changed'
  }
  await expect(restore(api, storage, 'verified')).rejects.toBe('changed')
  expect(collect(storage)).toEqual(before)
  api.commit = async (token, prefs) => {
    await commit(token, prefs)
    throw Error('response lost')
  }
  expect(await restore(api, storage, 'verified')).toBe(backup)
  expect(collect(storage)).toEqual(next)
})

it('rejects unknown fields before overwriting current keys', async () => {
  const { api, storage, next } = setup()
  Object.assign(next, { provider: 'untrusted' })
  await expect(restore(api, storage, 'verified')).rejects.toBe('preferences')
  expect(storage.getItem('umi.provider')).toBe('local connection')
  expect(api.commit).not.toHaveBeenCalled()
})

it('moves saved WebView settings both ways without copying local access or losing edits on rollback', async () => {
  const a = setup()
  const b = setup()
  a.storage.setItem('umi.language', 'en')
  a.storage.setItem('umi.layout', '"board"')
  a.storage.setItem('umi.quote.2', '"引用"')
  b.storage.setItem('umi.provider', 'B connection')
  b.storage.setItem('umi.agents', 'B configuration')
  b.storage.setItem('umi.draft.9', 'B original')
  b.storage.setItem('umi.toolGrants', 'B only')
  function select(from: Storage, target: ReturnType<typeof setup>) {
    const original = target.api.prepare
    const snapshot = collect(from)
    target.api.prepare = async (token, current) => ({
      ...(await original(token, current)),
      preferences: snapshot,
    })
  }
  select(a.storage, b)
  await restore(b.api, b.storage, 'from-a')
  expect(collect(b.storage)).toEqual(collect(a.storage))
  expect(b.storage.getItem('umi.provider')).toBe('B connection')
  expect(b.storage.getItem('umi.agents')).toBe('B configuration')
  b.storage.setItem('umi.language', 'zh-CN')
  b.storage.setItem('umi.draft.2', 'B draft')
  a.storage.setItem('umi.chat', 'A before return')
  const originalA = collect(a.storage)
  select(b.storage, a)
  const commit = a.api.commit
  a.api.commit = async () => {
    throw 'changed'
  }
  await expect(restore(a.api, a.storage, 'from-b')).rejects.toBe('changed')
  expect(collect(a.storage)).toEqual(originalA)
  a.api.commit = commit
  await restore(a.api, a.storage, 'from-b-retry')
  expect(collect(a.storage)).toEqual(collect(b.storage))
  expect(a.storage.getItem('umi.provider')).toBe('local connection')
  expect(a.storage.getItem('umi.agents')).toBe('private configuration')
  expect(a.storage.getItem('umi.toolGrants')).toBeNull()
})
