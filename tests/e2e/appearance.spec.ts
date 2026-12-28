import { test, expect } from './fixture'
import type { Locator } from '@playwright/test'

async function colors(el: Locator) {
  return el.evaluate((node) => {
    const css = getComputedStyle(node)
    const luminance = (rgb: string) => {
      const [r = NaN, g = NaN, b = NaN] = rgb
        .match(/\d+/g)!
        .slice(0, 3)
        .map((value) => {
          const x = Number(value) / 255
          return x <= 0.04045 ? x / 12.92 : ((x + 0.055) / 1.055) ** 2.4
        })
      return 0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05
    }
    const bg = luminance(css.backgroundColor),
      fg = luminance(css.color)
    return { fill: css.backgroundColor, contrast: Math.max(bg, fg) / Math.min(bg, fg) }
  })
}
test('对话用灰底深字，操作用炭黑，杏橙仅用于小面积强调', async ({ page }) => {
  const click = (name: string) => page.getByRole('button', { name, exact: true }).click()
  await expect(page.locator('.intro .wordmark')).toBeVisible()
  expect(
    await page.evaluate(async () => {
      const logo = new Image()
      logo.src = '/umi-logo.svg'
      await logo.decode()
      return logo.naturalWidth
    }),
  ).toBeGreaterThan(0)
  await click('查看示例')
  await expect(page.locator('.requests')).toBeVisible()
  const bubble = await colors(page.locator('.me p').first())
  expect(bubble.fill).toBe('rgb(235, 235, 235)')
  expect(bubble.contrast).toBeGreaterThanOrEqual(4.5)
  await expect(page.locator('.me p').first()).toHaveCSS('color', 'rgb(34, 34, 34)')
  await expect(page.locator('#nav .count').first()).toHaveCSS(
    'background-color',
    'rgb(255, 165, 101)',
  )
  const action = 'rgb(38, 38, 38)'
  await page.getByLabel('对话输入').fill('我来确认评审时间')
  await expect(page.locator('#chatbox .send')).toBeEnabled()
  await expect(page.locator('#chatbox .send')).toHaveCSS('background-color', action)
  await page.locator('[data-nav=tasks]').click()
  const primary = page.locator('.work .primary')
  const button = await colors(primary)
  expect(button.fill).toBe(action)
  expect(button.contrast).toBeGreaterThanOrEqual(4.5)
  await primary.hover()
  await page.evaluate(() =>
    Promise.all(
      document
        .getAnimations()
        .filter((a) => a instanceof CSSTransition)
        .map((a) => a.finished.catch(() => {})),
    ),
  )
  expect((await colors(primary)).contrast).toBeGreaterThanOrEqual(4.5)
  await page.locator('[data-nav=chat]').click()
  await click('退出示例')
  await expect(page.getByLabel('对话输入')).toHaveValue('')
})
