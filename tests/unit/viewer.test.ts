import { expect, it } from 'vitest'
import { pageUrl, useViewer } from '../../src/viewer'
it('rejects active schemes, local hosts, credentials and nonstandard ports', () => {
  for (const raw of [
    'https://localhost',
    'https://a.localhost',
    'https://tauri.localhost',
    'javascript:alert(1)',
    'file:///a',
    'https://user:pw@app.test',
    'https://127.0.0.1',
    'https://127.1',
    'https://example.org:8443',
    'https://[::1]/',
  ])
    expect(pageUrl(raw)).toBeUndefined()
  expect(pageUrl('https://example.org')).toBe('https://example.org/')
})
it('discard forward history after a new branch and clear it on close', () => {
  const v = useViewer()
  v.visit({ kind: 'document', id: 1 })
  v.visit({ kind: 'task', id: 2 })
  v.move(-1)
  expect(v.canForward.value).toBe(true)
  v.visit({ kind: 'web', url: 'https://example.org/' })
  expect(v.canForward.value).toBe(false)
  v.close()
  expect(v.current.value).toBeUndefined()
  expect(v.canBack.value).toBe(false)
})
