import { test, expect } from './fixture'

test('optional diagnostics distinguish zero from unknown and clear on request', async ({
  page,
}) => {
  await page.getByRole('button', { name: '设置', exact: true }).click()
  await page.getByRole('button', { name: '开启记录' }).click()
  const row = page.locator('.history-row')
  await expect(row).toContainText('fixture-model')
  await expect(row).toContainText('请求超时')
  await expect(row).toContainText('输入 token · 0')
  await expect(row).not.toContainText('USD')
  await expect(row).not.toContainText('输出 token')
  await page.getByRole('button', { name: '清空记录', exact: true }).click()
  await expect(row).toHaveCount(0)
  await page.getByRole('button', { name: '关闭并清空' }).click()
  await expect(page.getByRole('button', { name: '开启记录' })).toBeVisible()
  await expect(page.locator('.pref-feature')).toContainText('仅记录')
})
