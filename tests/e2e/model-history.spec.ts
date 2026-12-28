import { test, expect } from './fixture'

test('optional diagnostics distinguish zero from unknown and clear on request', async ({
  page,
}) => {
  await page.getByRole('button', { name: '设置', exact: true }).click()
  const section = page.getByRole('button', { name: '连接诊断' })
  const toggle = page.getByRole('switch', { name: '记录模型调用' })
  await expect(toggle).toHaveCount(0)
  await section.press('Enter')
  await expect(toggle).toHaveAttribute('aria-checked', 'false')
  await expect(page.getByText(/关闭即清空/)).toBeVisible()
  await toggle.press('Space')
  await expect(toggle).toHaveAttribute('aria-checked', 'true')
  await page.getByRole('button', { name: '刷新记录' }).click()
  const row = page.locator('.history-row')
  await expect(row).toContainText('fixture-model')
  await expect(row).toContainText('请求超时')
  await expect(row).toContainText('输入 token · 0')
  await expect(row).not.toContainText('USD')
  await expect(row).not.toContainText('输出 token')
  const more = page.getByRole('button', { name: '更多操作' })
  await expect(page.getByRole('button', { name: '清空记录' })).toHaveCount(0)
  await more.press('Enter')
  await page.getByRole('button', { name: '清空记录', exact: true }).click()
  await expect(row).toHaveCount(0)
  await expect(more).toBeDisabled()
  await expect(toggle).toHaveAttribute('aria-checked', 'true')
  await toggle.click()
  await expect(toggle).toHaveAttribute('aria-checked', 'false')
  await section.press('Space')
  await expect(toggle).toHaveCount(0)
  await expect(page.locator('.pref-feature')).toContainText('仅记录')
})

test('diagnostics recover after a failed status read', async ({ page }) => {
  await page.getByRole('button', { name: '设置', exact: true }).click()
  await page.evaluate(() => {
    const bridge = (
      window as unknown as {
        __TAURI_INTERNALS__: { invoke: (name: string, payload: unknown) => Promise<unknown> }
      }
    ).__TAURI_INTERNALS__
    const invoke = bridge.invoke
    bridge.invoke = async (name, payload) => {
      if (name !== 'model_history') return invoke(name, payload)
      bridge.invoke = invoke
      throw new Error('private fixture')
    }
  })
  await page.getByRole('button', { name: '连接诊断' }).click()
  const toggle = page.getByRole('switch', { name: '记录模型调用' })
  await expect(toggle).toBeDisabled()
  await expect(page.locator('.history-panel [role=alert]')).not.toContainText('private fixture')
  await page.locator('.history-panel').getByRole('button', { name: '重试' }).click()
  await expect(toggle).toBeEnabled()
  await expect(toggle).toHaveAttribute('aria-checked', 'false')
})
