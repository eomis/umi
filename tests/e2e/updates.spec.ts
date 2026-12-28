import { test, expect } from './fixture'
const candidate = {
  version: '1.10.0',
  sha256: 'b'.repeat(64),
  name: 'UMI-1.10.0-windows-x86_64-setup.exe',
  size: 11534336,
  signing: 'unsigned',
}
test('update checks are opt-in, downloads are explicit and verification failures can recover', async ({
  page,
}) => {
  const button = (name: string) => page.getByRole('button', { name, exact: true })
  const settings = async () => {
    await button('设置').click()
    await button('通用').click()
  }
  const read = (key: string) => page.evaluate((k) => sessionStorage.getItem(k), key)
  await settings()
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
  await settings()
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
  await button('Download and verify').click()
  await expect(page.getByText(/SHA-256 matched/)).toBeVisible()
  await expect(button('Download and verify')).toHaveCount(0)
  expect(await page.locator('main').evaluate((el) => el.scrollWidth <= el.clientWidth)).toBe(true)
  if (process.env.UMI_SHOTS) await page.screenshot({ path: '.tools/update-settings.png' })
  await page.getByRole('switch', { name: 'Check when UMI starts' }).click()
  await page.reload()
  await button('Settings').click()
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
