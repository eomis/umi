import { test, expect } from './fixture'

test('a pointer-opened activity panel does not draw a stray close-button ring', async ({
  page,
}) => {
  await page.locator('.chat-identity').click()
  const dialog = page.getByRole('dialog')
  const close = dialog.getByRole('button', { name: '关闭', exact: true })
  await expect(close).toBeFocused()
  await expect(close).toHaveCSS('outline-style', 'none')
  await page.keyboard.press('Tab')
  const focused = dialog.locator('button:focus')
  await expect(focused).toHaveCSS('outline-style', 'none')
  await expect(focused).not.toHaveCSS('box-shadow', 'none')
  await page.keyboard.press('Escape')
  await expect(dialog).toHaveCount(0)
  await expect(page.locator('.chat-identity')).toBeFocused()
})
