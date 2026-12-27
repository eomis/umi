import { existsSync, readFileSync, readdirSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { expect, it } from 'vitest'

it('pairs English and Chinese guides and resolves their local links', () => {
  for (const dir of ['.', 'docs']) {
    const pages = readdirSync(dir).filter((name) => name.endsWith('.md'))
    for (const name of pages) {
      const page = join(dir, name)
      const source = readFileSync(page, 'utf8')
      const counterpart = name.endsWith('.zh-CN.md')
        ? name.replace('.zh-CN.md', '.md')
        : name.replace('.md', '.zh-CN.md')
      expect(pages, page).toContain(counterpart)
      expect(source, page).toContain('](' + counterpart + ')')
      for (const [, link] of source.matchAll(/\]\(([^)\s#]+)/g)) {
        if (!link || /^https?:\/\//.test(link)) continue
        expect(existsSync(resolve(dir, decodeURIComponent(link))), page + ' → ' + link).toBe(true)
      }
    }
  }
})

it('uses matching, unique case numbers in both guides', () => {
  const numbers = (file: string) => readFileSync(file, 'utf8').match(/\bD\d+\b/g) ?? []
  const ids = numbers('docs/cases.md')
  expect(ids.length).toBeGreaterThan(0)
  expect(new Set(ids).size).toBe(ids.length)
  expect(numbers('docs/cases.zh-CN.md')).toEqual(ids)
})
