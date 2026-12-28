import { test, expect } from './fixture'

test('filters render as desktop choices, with keyboard selection and dismissal', async ({
  page,
}) => {
  await page.locator('[data-nav=tasks]').click()
  const filter = page.getByLabel('筛选事项')
  await filter.click()
  const popup = page.locator('#desktop-popup')
  await expect(popup).toBeVisible()
  await expect(popup.getByRole('option', { selected: true })).toContainText('全部事项')
  if (process.env.UMI_SHOTS) await page.screenshot({ path: '.tools/choices.png' })
  await page.keyboard.press('ArrowDown')
  await page.keyboard.press('Enter')
  await expect(filter).toHaveValue('pinned')
  await expect(popup).toHaveCount(0)
  await filter.press('Space')
  await expect(popup).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(filter).toBeFocused()
  await expect(filter).toHaveValue('pinned')
  await filter.click()
  await popup.getByRole('option', { name: '全部事项' }).click()
  await expect(filter).toHaveValue('all')
})

test('a text context menu has edit actions while the rest of the desktop has none', async ({
  page,
}) => {
  const editor = page.getByLabel('对话输入')
  await editor.fill('A draft')
  await editor.click({ button: 'right' })
  const menu = page.getByRole('menu')
  await expect(menu.getByText('全选')).toBeVisible()
  await menu.getByText('全选').click()
  await expect
    .poll(() => editor.evaluate((el: HTMLTextAreaElement) => [el.selectionStart, el.selectionEnd]))
    .toEqual([0, 7])
  await editor.press('End')
  await editor.click({ button: 'right' })
  await page.keyboard.press('Escape')
  await expect(menu).toHaveCount(0)
  const prevented = await page
    .locator('#nav')
    .evaluate(
      (el) => !el.dispatchEvent(new MouseEvent('contextmenu', { bubbles: true, cancelable: true })),
    )
  expect(prevented).toBe(true)
  await expect(menu).toHaveCount(0)
})

test('date and time menus in a modal do not submit or escape the parent form', async ({ page }) => {
  await page.locator('[data-nav=agenda]').click()
  await page.getByRole('button', { name: '新建日程' }).click()
  const date = page.locator('input[type=date]')
  const time = page.locator('input[type=time]')
  await date.click()
  const popup = page.locator('#desktop-popup')
  await expect(popup).toBeVisible()
  if (process.env.UMI_SHOTS) await page.screenshot({ path: '.tools/datemenu.png' })
  await popup.getByLabel('下个月').click()
  const chosen = popup.locator('.days button').nth(15)
  const day = await chosen.getAttribute('aria-label')
  await chosen.click()
  await expect(date).toHaveValue(day!)
  await time.click()
  await popup.locator('input').fill('15:42')
  await popup.getByText('完成').click()
  await expect(time).toHaveValue('15:42')
  await time.press('Space')
  await expect(popup).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(popup).toHaveCount(0)
  await expect(time).toBeFocused()
})
