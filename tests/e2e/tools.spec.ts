import type { Page } from '@playwright/test'
import { empty } from '../../src/domain'
import { story } from '../../src/example'
import { test, expect } from './fixture'
import type { ToolCommand, ToolRun } from '../../src/tools'
import { noGrants } from '../../src/tools'

for (const viewport of [
  { width: 940, height: 630 },
  { width: 1280, height: 820 },
]) {
  test('事项工具预览、取消与单次确认 ' + viewport.width, async ({ page }) => {
    await page.setViewportSize(viewport)
    await mockTools(page)
    const click = (name: string) => page.getByRole('button', { name, exact: true }).last().click()
    await click('事项')
    await click('新建事项')
    await page.getByLabel('事项标题').fill('验收')
    await click('创建事项')
    await click('事项操作')
    await click('事项工具')
    await click('工具权限')
    await expect(page.getByText('全部撤销')).toHaveCount(0)
    await expect(page.getByText(/所有事项共用/)).toBeVisible()
    await expect(page.locator('dialog[open]')).toHaveCount(2)
    await page.getByLabel('授权目录').fill('/fixture/documents')
    await page.getByLabel('新建文本文件').check()
    await click('保存')
    await page.getByLabel('目录内的相对路径').fill('notes.md')
    await page.getByLabel('文件内容').fill('Draft <code> & text')
    await click('预览操作')
    await expect(page.getByText('/fixture/documents/notes.md')).toBeVisible()
    await expect(page.locator('pre')).toHaveText('Draft <code> & text')
    await click('取消')
    expect(await page.evaluate(() => sessionStorage.getItem('executed'))).toBeNull()
    await click('预览操作')
    await click('确认并执行一次')
    await expect(page.getByText('已创建 notes.md', { exact: true })).toBeVisible()
    await expect(page.getByRole('button', { name: '复制位置' })).toBeVisible()
    expect(await page.evaluate(() => sessionStorage.getItem('executed'))).toBe('2')
    await page.getByText('近期执行记录').click()
    await expect(page.locator('details article')).toHaveCount(2)
    await page.keyboard.press('Escape')
    await expect(page.locator('#desk')).toBeVisible()
  })
}

async function mockTools(page: Page) {
  await page.evaluate((initial) => {
    const api = (
      window as unknown as {
        __TAURI_INTERNALS__: {
          invoke: (cmd: string, payload: { command: ToolCommand }) => Promise<unknown>
        }
      }
    ).__TAURI_INTERNALS__
    const invoke = api.invoke
    let policy = { revision: 0, grants: initial }
    const history: ToolRun[] = []
    api.invoke = async (cmd, payload) => {
      if (cmd === 'choose_tool_folder') return '/fixture/documents'
      if (cmd !== 'tool_command') return invoke(cmd, payload)
      const c = payload.command
      if (c.kind === 'policy') return structuredClone(policy)
      if (c.kind === 'configure') {
        policy = { revision: policy.revision + 1, grants: c.grants }
        return structuredClone(policy)
      }
      if (c.kind === 'history') return structuredClone(history)
      if (c.kind === 'preview' && c.action.kind === 'create') {
        const id = history.length + 1
        const target = policy.grants.root + '/' + c.action.path
        history.unshift({
          id,
          kind: c.action.kind,
          target,
          state: 'preview',
          updated: 1,
          reason: '',
          digest: null,
          bytes: null,
        })
        return {
          id,
          ticket: 'once',
          kind: 'create',
          target,
          details: c.action.body,
          source: c.action.source,
        }
      }
      if (c.kind === 'cancel' && history[0]) {
        history[0].state = 'cancelled'
        return null
      }
      if (c.kind === 'approve' && c.ticket === 'once' && c.id === history[0]?.id) {
        history[0].state = 'succeeded'
        sessionStorage.setItem('executed', String(c.id))
        return {
          kind: 'create',
          name: 'notes.md',
          path: history[0].target,
          run: c.id,
          comment: 3,
        }
      }
      throw Error('unexpected tool command')
    }
  }, noGrants())
}

test('评论草稿选取目录后只预览，取消不写入，重新打开仍需确认', async ({ page }) => {
  await page.setViewportSize({ width: 940, height: 630 })
  const db = empty()
  const created = Math.floor(Date.now() / 1000)
  db.tasks = [
    {
      ...story().tasks[0]!,
      id: 1,
      title: '访谈汇总',
      status: 'active',
      space: null,
      archived: false,
    },
  ]
  db.docs = [
    { id: 7, task: 1, created, title: 'notes.md', kind: '文档', body: 'Draft <code> & text\n' },
  ]
  db.comments = [
    { id: 1, task: 1, created, role: 'user', body: '请把访谈结论保存到 notes.md' },
    {
      id: 2,
      task: 1,
      created,
      role: 'assistant',
      body: '已存为事项资料。还没有写入文件夹。',
      receipt: null,
      run: { document: 7, source: 'fixture', outcome: '生成事项资料', elapsed: 1, input: 1 },
    },
  ]
  await page.evaluate((state) => localStorage.setItem('fixture', JSON.stringify(state)), db)
  await page.reload()
  await mockTools(page)
  const click = (name: string) => page.getByRole('button', { name, exact: true }).last().click()
  await click('事项')
  await page.getByText('访谈汇总', { exact: true }).last().click()
  await expect(page.getByRole('button', { name: '保存到文件夹…' })).toBeInViewport()
  await click('保存到文件夹…')
  await click('选择文件夹…')
  await expect(page.getByLabel('授权目录')).toHaveValue('/fixture/documents')
  await click('授权并预览')
  await expect(page.locator('pre')).toHaveText('Draft <code> & text')
  await expect(page.getByText('/fixture/documents/notes.md')).toBeVisible()
  await click('取消')
  expect(await page.evaluate(() => sessionStorage.getItem('executed'))).toBeNull()
  await click('保存到文件夹…')
  await expect(page.getByText('/fixture/documents/notes.md')).toBeVisible()
  await click('确认并执行一次')
  await expect(page.getByText('已创建 notes.md', { exact: true })).toBeVisible()
  expect(await page.evaluate(() => sessionStorage.getItem('executed'))).toBe('2')
})
