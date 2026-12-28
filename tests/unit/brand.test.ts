import { readFileSync, readdirSync } from 'node:fs'
import { paths, pose } from '../../src/ui/soft'
import { expect, it } from 'vitest'

it('全局和 Vue 组件样式没有失效的变量引用', () => {
  const files = readdirSync('src', { recursive: true, encoding: 'utf8' }).filter((name) =>
    /\.(css|vue)$/.test(name),
  )
  const styles = files.map((name) => readFileSync('src/' + name, 'utf8')).join('\n')
  const defined = new Set(Array.from(styles.matchAll(/(--[\w-]+)\s*:/g), (m) => m[1]))
  const used = new Set(Array.from(styles.matchAll(/var\(\s*(--[\w-]+)/g), (m) => m[1]))
  expect([...used].filter((name) => !defined.has(name))).toEqual([])
})

it('软耳头像、字标、动效和大小图标共用同一条轮廓', () => {
  const source = (file: string) => readFileSync(file, 'utf8')
  const mark = source('public/umi-mark.svg')
  const outline = mark.match(/ d="(M[^"]+?Z)/)?.[1]
  expect(outline).toBeTruthy()
  for (const file of [
    'umi',
    'umi-logo',
    'umi-mark-compact',
    'umi-nav',
    'umi-compact',
    'umi-micro',
  ]) {
    const art = source('public/' + file + '.svg')
    expect(art).toContain(outline)
    expect(art).not.toContain('#ffa565')
  }
  const resting = paths(pose('idle', 0, undefined, true))
  expect(resting[0]).toBe(outline)
  expect(mark).toContain(resting.join(''))
})

it('Windows 图标包含六档尺寸且目录与 PNG 大小相符', () => {
  const file = readFileSync('src-tauri/icons/icon.ico')
  const sizes = Array.from({ length: file.readUInt16LE(4) }, (_, i) => {
    const header = 6 + 16 * i
    const size = file.readUInt8(header) || 256
    const start = file.readUInt32LE(header + 12)
    expect(file.readUInt32BE(start + 16)).toBe(size)
    expect(file.readUInt32BE(start + 20)).toBe(size)
    return size
  })
  expect(sizes).toEqual([16, 24, 32, 48, 64, 256])
})

it('uses the same lowercase name in both languages, the wordmark and the native shell', () => {
  const json = (file: string) => JSON.parse(readFileSync(file, 'utf8'))
  for (const lang of ['en', 'zh-CN']) expect(json('src/i18n/' + lang + '.json').umi).toBe('umi')
  const config = json('src-tauri/tauri.conf.json')
  expect(config.productName).toBe('umi')
  expect(config.app.windows[0].title).toBe('umi')
  expect(readFileSync('public/umi-logo.svg', 'utf8')).toContain('<title>umi</title>')
})
