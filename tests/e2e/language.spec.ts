import { test, expect } from './fixture'
test.use({ locale: 'en-US' })
test('English UI follows system language and preserves drafts and stored labels on switch', async ({
  page,
}) => {
  const click = (name: string) => page.getByRole('button', { name, exact: true }).click()
  const shot = async (name: string) => {
    if (process.env.UMI_SHOTS)
      await page.screenshot({ animations: 'disabled', path: '.tools/en-' + name + '.png' })
  }
  await expect(page.locator('html')).toHaveAttribute('lang', 'en')
  await expect(page.getByLabel('Message input')).toBeVisible()
  await shot('start')
  await page.getByLabel('Message input').fill('保留原文 / Keep this draft')
  await click('Calendar')
  await click('New event')
  await page.getByLabel('Event', { exact: true }).fill('项目复盘')
  await page
    .getByRole('combobox', { name: 'Type', exact: true })
    .selectOption({ label: 'Follow-up' })
  await click('Save')
  await expect(page.locator('.event')).toContainText('Follow-up')
  await click('Settings')
  await shot('settings')
  await click('Profile & access')
  await shot('access')
  await page.locator('select[aria-label^=Language]').selectOption('zh-CN')
  await click('返回 umi')
  await expect(page.locator('.event')).toContainText('跟进')
  await expect(page.locator('.event')).toContainText('项目复盘')
  await page.reload()
  await expect(page.getByLabel('对话输入')).toHaveValue('保留原文 / Keep this draft')
  await click('设置')
  await click('个人与权限')
  await page.locator('select[aria-label^=Language]').selectOption('en')
  await click('Back to umi')
  await expect(page.getByLabel('Message input')).toHaveValue('保留原文 / Keep this draft')
})
test('English demo covers all primary screens and narrow settings', async ({ page }) => {
  const click = (name: string) => page.getByRole('button', { name, exact: true }).click()
  const shot = async (name: string) => {
    await expect(page.locator('#app')).not.toContainText(/\p{Script=Han}/u)
    if (process.env.UMI_SHOTS)
      await page.screenshot({ animations: 'disabled', path: '.tools/en-' + name + '.png' })
  }
  await click('View demo')
  await expect(page.locator('.requests')).toBeVisible()
  await shot('home')
  await page.locator('.askLine').first().click()
  await expect(page.locator('#viewer')).toBeVisible()
  await shot('item')
  await page.keyboard.press('Escape')
  for (const [name, key] of [
    ['Tasks', 'board'],
    ['Calendar', 'agenda'],
    ['Library', 'files'],
  ] as const) {
    await page.locator('#nav [data-nav]').filter({ hasText: name }).click()
    await shot(key)
  }
  await page.setViewportSize({ width: 940, height: 630 })
  await click('Settings')
  for (const pageName of ['Connections', 'Agents', 'Memory', 'Profile & access']) {
    await click(pageName)
    expect((await page.locator('main').innerText()).replace('简体中文', '')).not.toMatch(
      /\p{Script=Han}/u,
    )
    expect(await page.locator('main').evaluate((el) => el.scrollWidth <= el.clientWidth)).toBe(true)
  }
})
