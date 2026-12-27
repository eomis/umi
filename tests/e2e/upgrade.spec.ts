import { test, expect } from './fixture'
test('升级保留草稿与连接，新版偏好优先，示例不触发导入', async ({ page }) => {
  await page.evaluate(() => {
    localStorage.setItem('molly.provider', JSON.stringify({ type: 'ollama', model: 'demo-legacy' }))
    localStorage.setItem('molly.name', JSON.stringify('旧名'))
    localStorage.setItem('umi.name', JSON.stringify('新名'))
    localStorage.setItem('molly.chat', '未发出的内容')
  })
  await page.goto('/?example')
  await expect(page.locator('.requests')).toBeVisible()
  expect(await page.evaluate(() => localStorage.getItem('molly.chat'))).toBe('未发出的内容')
  await page.goto('/')
  await expect(page).toHaveTitle('UMI')
  await expect(page.getByLabel('对话输入')).toHaveValue('未发出的内容')
  await expect(page.locator('#chatbox')).toBeVisible()
  await expect(page.getByText('demo-legacy', { exact: true })).toHaveCount(0)
  await expect
    .poll(() => page.evaluate(() => localStorage.getItem('umi.provider')))
    .toContain('demo-legacy')
  expect(await page.evaluate(() => JSON.parse(localStorage.getItem('umi.name')!))).toBe('新名')
  await page.getByLabel('对话输入').fill('新内容')
  await page.reload()
  await expect(page.getByLabel('对话输入')).toHaveValue('新内容')
})

test('旧配色偏好与示例链接不影响当前配色，保留旧值供回退', async ({ page }) => {
  await page.evaluate(() => localStorage.setItem('umi.tone', JSON.stringify('cherry')))
  const signal = () =>
    page.evaluate(() =>
      getComputedStyle(document.documentElement).getPropertyValue('--signal').trim(),
    )
  const initial = await signal()
  expect(initial).toBe('#ffa565')
  for (const url of ['/?example&tone=grape', '/']) {
    await page.goto(url)
    expect(await signal()).toBe(initial)
    await expect(page.locator('#nav .nav.active')).toHaveCSS('color', 'rgb(34, 34, 34)')
    expect(await page.evaluate(() => localStorage.getItem('umi.tone'))).toBe(
      JSON.stringify('cherry'),
    )
  }
})
