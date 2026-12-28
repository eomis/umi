import { test, expect } from './fixture'
import type { ToolCommand, ToolRun } from '../../src/tools'
import { noGrants } from '../../src/tools'

for (const viewport of [
  { width: 940, height: 630 },
  { width: 1280, height: 820 },
]) {
  test('事项工具预览、取消与单次确认 ' + viewport.width, async ({ page }) => {
    await page.setViewportSize(viewport)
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
          return { id, ticket: 'once', kind: 'create', target, details: c.action.body }
        }
        if (c.kind === 'cancel' && history[0]) {
          history[0].state = 'cancelled'
          return null
        }
        if (c.kind === 'approve' && c.ticket === 'once' && c.id === history[0]?.id) {
          history[0].state = 'succeeded'
          sessionStorage.setItem('executed', String(c.id))
          return ''
        }
        throw Error('unexpected tool command')
      }
    }, noGrants())
    const click = (name: string) => page.getByRole('button', { name, exact: true }).last().click()
    await click('事项')
    await click('新建事项')
    await page.getByLabel('事项标题').fill('验收')
    await click('创建事项')
    await click('事项工具')
    await click('工具权限')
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
    await expect(page.getByText('执行成功', { exact: true })).toBeVisible()
    expect(await page.evaluate(() => sessionStorage.getItem('executed'))).toBe('2')
    await page.getByText('近期执行记录').click()
    await expect(page.locator('details article')).toHaveCount(2)
    await page.keyboard.press('Escape')
    await expect(page.locator('#desk')).toBeVisible()
  })
}
