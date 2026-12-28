import type { Page } from '@playwright/test'
import { test, expect } from './fixture'
import { empty } from '../../src/domain'
import { story } from '../../src/example'

// Exercise the actual Vue entry point, but never register a shortcut or request OS access.
async function mockDesktop(page: Page) {
  await page.addInitScript(() => {
    const win = window as unknown as {
      isTauri: boolean
      __TAURI_INTERNALS__: {
        invoke: (cmd: string, args: Record<string, unknown>) => Promise<unknown>
      }
    }
    win.isTauri = true
    // Allow either init script to run first.
    document.addEventListener('readystatechange', () => {
      if (document.readyState !== 'interactive') return
      const invoke = win.__TAURI_INTERNALS__.invoke
      win.__TAURI_INTERNALS__.invoke = async (command, args) => {
        if (command === 'desktop_bind') {
          const events = args.events as { onmessage: (message: unknown) => void }
          window.addEventListener('action', (event) =>
            events.onmessage((event as CustomEvent).detail),
          )
          return
        }
        if (command === 'desktop_shortcut' && args.enabled && !sessionStorage.getItem('free'))
          throw Error('conflict')
        if (command === 'desktop_notifications' && args.request && !sessionStorage.getItem('allow'))
          throw Error('denied')
        if (command === 'desktop_schedule')
          sessionStorage.setItem('plan', JSON.stringify(args.dates))
        if (command.startsWith('desktop_') || command === 'sync_scheduler') return
        return invoke(command, args)
      }
    })
  })
}

test('桌面开关、拒绝通知、快捷键草稿与通知跳转', async ({ page }) => {
  const data = empty()
  data.tasks = [
    { ...story().tasks[0]!, id: 3, title: 'Receipt', status: 'active', archived: false },
  ]
  data.dates = [
    { id: 21, task: 3, kind: '提醒', title: 'Private', day: '2031-02-27', time: '10:00' },
  ]
  await page.evaluate((db) => localStorage.setItem('fixture', JSON.stringify(db)), data)
  await mockDesktop(page)
  await page.reload()
  const click = (name: string) => page.getByRole('button', { name, exact: true }).click()
  const toggle = (name: string) => page.getByRole('switch', { name })
  await page.getByLabel('对话输入').fill('Draft')
  await click('设置')
  await click('通用')
  await expect(page.getByRole('switch', { checked: true })).toHaveCount(0)
  await toggle('关闭窗口后继续运行').click()
  await toggle('全局快捷键').click()
  await expect(page.getByRole('alert')).toContainText('按键冲突')
  await expect(toggle('全局快捷键')).not.toBeChecked()
  await page.evaluate(() => sessionStorage.setItem('free', '1'))
  await toggle('全局快捷键').focus()
  await page.keyboard.press('Space')
  await expect(toggle('全局快捷键')).toBeChecked()
  await toggle('系统通知').click()
  await expect(page.getByRole('alert')).toContainText('通知权限')
  await expect(toggle('系统通知')).not.toBeChecked()
  await page.evaluate(() => sessionStorage.setItem('allow', '1'))
  await toggle('系统通知').click()
  await expect(toggle('系统通知')).toBeChecked()
  await page.reload()
  await page.setViewportSize({ width: 940, height: 630 })
  await click('设置')
  await click('通用')
  await expect(page.getByRole('switch', { checked: true })).toHaveCount(3)
  expect(await page.locator('main').evaluate((el) => el.scrollWidth <= el.clientWidth)).toBe(true)
  await page.evaluate(() =>
    window.dispatchEvent(new CustomEvent('action', { detail: { kind: 'compose' } })),
  )
  await expect(page.getByLabel('对话输入')).toBeFocused()
  await expect(page.getByLabel('对话输入')).toHaveValue('Draft')
  await click('日程')
  await click('新建日程')
  await page.evaluate(() => {
    const [date] = JSON.parse(sessionStorage.getItem('plan')!)
    window.dispatchEvent(new CustomEvent('action', { detail: { kind: 'reminder', ...date } }))
  })
  await expect(page.locator('dialog.sheet')).toBeVisible()
  await click('取消')
  await expect(page.locator('#desk')).toContainText('Receipt')
  await page.keyboard.press('Escape')
  await click('设置')
  await click('通用')
  for (const id of ['全局快捷键', '系统通知', '关闭窗口后继续运行']) {
    await toggle(id).click()
    await expect(toggle(id)).not.toBeChecked()
  }
})

test('English demo disables desktop controls and preserves real preferences', async ({ page }) => {
  await page.evaluate(() => {
    localStorage.setItem('umi.language', 'en')
    localStorage.setItem('umi.keepRunning', 'true')
  })
  await page.setViewportSize({ width: 940, height: 630 })
  await page.goto('/?example')
  await page.getByRole('button', { name: 'Settings', exact: true }).click()
  await page.getByRole('button', { name: 'General', exact: true }).click()
  await expect(page.getByRole('switch', { disabled: true })).toHaveCount(3)
  expect(await page.locator('main').evaluate((el) => el.scrollWidth <= el.clientWidth)).toBe(true)
  expect(await page.locator('main').innerText()).not.toMatch(/\p{Script=Han}/u)
  expect(await page.evaluate(() => localStorage.getItem('umi.keepRunning'))).toBe('true')
})

test('事项操作暂停与恢复跟进，头像摘要和系统通知同步保留普通提醒', async ({ page }) => {
  const data = empty()
  data.tasks = [
    { ...story().tasks[0]!, id: 3, title: 'Release', status: 'active', archived: false },
  ]
  data.dates = [
    { id: 21, task: 3, kind: '提醒', title: 'Meeting', day: '2020-01-02', time: '10:00' },
    { id: 22, task: 3, kind: '跟进', title: 'Check', day: '2020-01-02', time: '10:30' },
  ]
  await page.evaluate((db) => {
    localStorage.setItem('fixture', JSON.stringify(db))
    localStorage.setItem('umi.notifications', 'true')
  }, data)
  await mockDesktop(page)
  await page.setViewportSize({ width: 940, height: 630 })
  await page.reload()
  const button = (name: string) => page.getByRole('button', { name, exact: true })
  const plan = () =>
    page.evaluate(() => {
      const dates = JSON.parse(sessionStorage.getItem('plan') ?? '[]') as { id: number }[]
      return dates.map((d) => d.id)
    })
  await expect.poll(plan).toEqual([21, 22])
  await button('umi 摘要').click()
  await page.locator('.alert-row').filter({ hasText: 'Check' }).locator('.run-input').click()
  await button('事项操作').click()
  await button('暂停跟进').press('Enter')
  await expect(button('恢复跟进')).toBeVisible()
  await expect.poll(plan).toEqual([21])
  await page.reload()
  await button('umi 摘要').click()
  await expect(page.locator('.alert-row')).toHaveCount(1)
  await expect(page.locator('.alert-row')).toContainText('Meeting')
  await page.locator('.alert-row .run-input').click()
  await button('事项操作').click()
  await button('恢复跟进').click()
  await expect(button('暂停跟进')).toBeVisible()
  await expect.poll(plan).toEqual([21, 22])
  await page.keyboard.press('Escape')
  await page.keyboard.press('Escape')
  await button('umi 摘要').click()
  await expect(page.locator('.alert-row')).toHaveCount(2)
})
