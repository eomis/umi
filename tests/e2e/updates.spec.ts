import { test, expect } from './fixture'
const candidate = {
  version: '1.10.0',
  sha256: 'b'.repeat(64),
  name: 'umi-1.10.0-windows-x86_64-setup.exe',
  size: 11534336,
  signing: 'unsigned',
}
test('update checks are opt-in, downloads are explicit and verification failures can recover', async ({
  page,
}) => {
  const button = (name: string) => page.getByRole('button', { name, exact: true })
  const read = (key: string) => page.evaluate((k) => sessionStorage.getItem(k), key)
  await expect(page.getByLabel('对话输入')).toBeVisible()
  const scans = Number(await read('discoverCount'))
  await button('设置').click()
  await expect(button('连接')).toHaveAttribute('aria-current', 'page')
  expect(Number(await read('discoverCount'))).toBe(scans + 1)
  await button('通用').click()
  expect(await read('checks')).toBeNull()
  await button('检查更新').click()
  await expect(page.getByText('已是最新版本。')).toBeVisible()
  await page.evaluate(
    (update) => sessionStorage.setItem('update', JSON.stringify(update)),
    candidate,
  )
  const toggle = page.getByRole('switch', { name: '启动时检查更新' })
  await expect(toggle).not.toBeChecked()
  await toggle.press('Space')
  await page.reload()
  await expect(page.locator('#nav .update-dot')).toBeVisible()
  await expect(page.getByLabel('对话输入')).toBeVisible()
  const before = await read('discoverCount')
  await button('设置').click()
  await expect(button('通用')).toHaveAttribute('aria-current', 'page')
  await expect(page.getByRole('heading', { name: /发现新版本/ })).toBeFocused()
  expect(await read('discoverCount')).toEqual(before)
  await expect(toggle).toBeChecked()
  expect(await read('checks')).toBe('2')
  await expect(page.getByText(/安装包未签名/)).toBeVisible()
  expect(await read('download')).toBeNull()
  await page.evaluate(() => sessionStorage.setItem('tampered', 'yes'))
  await button('下载并校验').click()
  await expect(page.getByText(/校验失败/)).toBeVisible()
  expect(JSON.parse((await read('download'))!)).toEqual({
    version: candidate.version,
    sha256: candidate.sha256,
  })
  await expect(button('下载并校验')).toHaveCount(0)
  await page.evaluate(() => sessionStorage.removeItem('tampered'))
  await button('检查更新').click()
  await page.setViewportSize({ width: 940, height: 630 })
  await button('个人与权限').click()
  await page.locator('select[aria-label^=Language]').selectOption('en')
  await button('General').click()
  await expect(page.getByText(/Unsigned installer/)).toBeVisible()
  await expect(page.getByText('SHA-256 checksum')).toBeVisible()
  await expect(page.getByText(candidate.sha256)).toBeHidden()
  await button('Download and verify').click()
  await expect(page.getByText(/SHA-256 matched/)).toBeVisible()
  await expect(page.getByText(/Unsigned installer/)).toBeInViewport()
  await expect(page.locator('#nav .update-dot')).toHaveCount(0)
  await expect(button('Download and verify')).toHaveCount(0)
  expect(await page.locator('main').evaluate((el) => el.scrollWidth <= el.clientWidth)).toBe(true)
  if (process.env.UMI_SHOTS) await page.screenshot({ path: '.tools/update-settings.png' })
  await page.getByRole('switch', { name: 'Check when umi starts' }).click()
  await page.reload()
  await button('Settings').click()
  await expect(button('Connections')).toHaveAttribute('aria-current', 'page')
  await button('General').click()
  expect(await read('checks')).toBe('3')
  await page.evaluate(() => sessionStorage.setItem('offline', 'yes'))
  await button('Check for updates').click()
  await expect(page.getByText(/Could not reach GitHub/)).toBeVisible()
})

test('demo makes no update request', async ({ page }) => {
  await page.goto('/?example')
  await page.getByRole('button', { name: '设置', exact: true }).click()
  await page.getByRole('button', { name: '通用', exact: true }).click()
  await expect(page.getByRole('button', { name: '检查更新' })).toBeDisabled()
  expect(await page.evaluate(() => sessionStorage.getItem('checks'))).toBeNull()
})

test('a keyboard update shortcut reveals the warning and keeps details optional in a narrow window', async ({
  page,
}) => {
  await page.setViewportSize({ width: 940, height: 630 })
  await page.evaluate((update) => {
    sessionStorage.setItem('update', JSON.stringify(update))
    localStorage.setItem('umi.checkUpdatesOnLaunch', 'true')
  }, candidate)
  await page.reload()
  await expect(page.getByLabel('对话输入')).toBeVisible()
  const gear = page.getByRole('button', { name: '设置', exact: true })
  await expect(gear).toHaveAttribute('title', '发现新版本')
  const scans = await page.evaluate(() => sessionStorage.getItem('discoverCount'))
  await gear.press('Enter')
  const heading = page.getByRole('heading', { name: /发现新版本.*1\.10\.0/ })
  const warning = page.getByText(/安装包未签名/)
  await expect(heading).toBeFocused()
  await expect(heading).toHaveAccessibleDescription(/安装包未签名/)
  await expect(page.getByRole('heading', { name: '应用更新' })).toBeInViewport({ ratio: 1 })
  await expect(warning).toBeInViewport({ ratio: 1 })
  await expect(page.getByText(candidate.sha256)).toBeHidden()
  await page.keyboard.press('Tab')
  const download = page.getByRole('button', { name: '下载并校验' })
  await expect(download).toBeFocused()
  await expect(download).toHaveAccessibleDescription(/安装包未签名/)
  await page.keyboard.press('Tab')
  await expect(page.getByText('SHA-256 校验值')).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(page.getByText(candidate.sha256)).toBeInViewport({ ratio: 1 })
  await expect(warning).toBeInViewport({ ratio: 1 })
  await page.keyboard.press('Space')
  await expect(page.getByText(candidate.sha256)).toBeHidden()
  await expect(warning).toBeInViewport({ ratio: 1 })
  expect(await page.evaluate(() => sessionStorage.getItem('download'))).toBeNull()
  expect(await page.evaluate(() => sessionStorage.getItem('discoverCount'))).toBe(scans)
})
