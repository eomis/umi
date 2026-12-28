import { test, expect } from './fixture'

test('备份预览需确认，覆盖保留本机配置，示例不能导出', async ({ page }) => {
  await page.setViewportSize({ width: 940, height: 630 })
  await page.getByLabel('对话输入').fill('old draft')
  await page.evaluate(() => {
    localStorage.setItem('umi.sources', '[]')
    localStorage.setItem('umi.private', 'synthetic')
    const bridge = (
      window as unknown as {
        __TAURI_INTERNALS__: { invoke: (key: string, args: unknown) => Promise<unknown> }
      }
    ).__TAURI_INTERNALS__
    const invoke = bridge.invoke
    bridge.invoke = async (key, args) => {
      if (key === 'export_backup') {
        sessionStorage.setItem('exported', JSON.stringify(args))
        return 'test.umi'
      }
      if (key === 'inspect_backup') {
        if (!(args instanceof ArrayBuffer) || args.byteLength !== 3) throw 'invalid'
        return {
          token: 'preview',
          created: 1700000000,
          schema: 9,
          messages: 1,
          tasks: 1,
          drafts: 1,
        }
      }
      if (key === 'cancel_restore') return
      if (key === 'prepare_restore') {
        if (!(args as { confirmed: boolean }).confirmed) throw 'changed'
        return {
          backup: 'before-restore.umi',
          preferences: { chat: 'restored draft', language: 'en' },
        }
      }
      if (key === 'commit_restore') {
        sessionStorage.setItem('committed', JSON.stringify(args))
        return
      }
      return invoke(key, args)
    }
  })
  const click = (name: string) => page.getByRole('button', { name, exact: true }).click()
  await click('设置')
  await click('个人与权限')
  await click('导出备份')
  await expect(page.getByRole('status')).toContainText('test.umi')
  const exported = await page.evaluate(() => sessionStorage.getItem('exported'))
  expect(exported).toContain('old draft')
  expect(exported).not.toContain('sources')
  expect(exported).not.toContain('synthetic')
  const select = (text: string) =>
    page.locator('input[accept=".umi"]').setInputFiles({
      name: 'test.umi',
      mimeType: 'application/octet-stream',
      buffer: Buffer.from(text),
    })
  await expect(page.locator('input[accept=".umi"]')).toBeHidden()
  await select('bad file')
  await expect(page.getByRole('alert')).toContainText('备份损坏')
  await select('umi')
  await expect(page.getByRole('button', { name: '确认覆盖并恢复' })).toBeDisabled()
  await page.keyboard.press('Escape')
  await expect(page.getByRole('dialog')).toHaveCount(0)
  expect(await page.evaluate(() => localStorage.getItem('umi.chat'))).toBe('old draft')
  await select('umi')
  await page.getByRole('checkbox').check()
  await click('确认覆盖并恢复')
  await expect(page.getByRole('dialog')).toContainText('before-restore.umi')
  await click('重新载入 UMI')
  await expect(page.getByLabel('Message input')).toHaveValue('restored draft')
  expect(await page.evaluate(() => localStorage.getItem('umi.private'))).toBe('synthetic')
  expect(await page.evaluate(() => sessionStorage.getItem('committed'))).toContain('restored draft')
  await click('Settings')
  await click('Profile & access')
  await expect(page.getByText('Backup & restore')).toBeVisible()
  expect(await page.locator('main').evaluate((el) => el.scrollWidth <= el.clientWidth)).toBe(true)
  await page.goto('/?example')
  await click('Settings')
  await click('Profile & access')
  await expect(page.getByText('Backup & restore')).toHaveCount(0)
})
