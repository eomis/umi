import { test, expect } from './fixture'
import { empty, type Action, type Message, type Overview } from '../../src/domain'
import { applyExample } from '../../src/example'
import fixture from '../fixtures/overview.json' with { type: 'json' }

// db/agent/scenarios.rs verifies this exact answer against the production
// SQLite query, receipt commit and read after restart.
function workspace() {
  const db = empty()
  for (const action of fixture.actions) applyExample(db, action as Action)
  const answer = structuredClone(fixture.answer)
  const overview = answer.run.overview as Overview
  const message: Message = {
    ...answer,
    role: 'assistant',
    created: Math.floor(Date.now() / 1000),
    run: {
      ...answer.run,
      source: '本机事项统计',
      elapsed: 0,
      overview,
    },
  }
  db.messages.push(message)
  db.review = {
    ...structuredClone(overview),
    order: fixture.order,
    validThrough: fixture.validThrough,
  }
  return db
}

test('概览使用回执里的顺序、跨年日期和点击目标', async ({ page }) => {
  await page.setViewportSize({ width: 940, height: 630 })
  await page.evaluate((db) => localStorage.setItem('fixture', JSON.stringify(db)), workspace())
  await page.reload()
  const reply = page.locator('#message-2')
  await expect(reply.locator('.agent-bubble')).toHaveText(fixture.answer.body)
  await expect(reply.locator('.overview-history')).toHaveCount(0)
  const cards = reply.locator('.askLine')
  await expect(cards).toHaveCount(3)
  await expect(cards.nth(0)).toContainText('已逾期')
  await expect(cards.nth(0)).toContainText('2020')
  await expect(cards.nth(1)).toContainText('2098')
  await expect(cards.nth(2)).toContainText('2099')
  await expect(reply).not.toContainText('回顾上次会议')
  for (const [index, item] of fixture.answer.run.overview.items.entries()) {
    const card = cards.nth(index)
    await expect(card).toHaveAttribute('data-task-id', String(item.id))
    await expect(card.locator('b')).toHaveText(item.next || item.title)
    await expect(card).toContainText(item.title)
    await card.focus()
    await card.press('Enter')
    await expect(page.locator('#viewer h1').first()).toHaveText(item.title)
    await expect(page.locator('#viewer')).toContainText('U-' + String(item.id).padStart(3, '0'))
    await page.keyboard.press('Escape')
  }
  await reply.getByRole('button', { name: /查看全部/ }).click()
  await expect(page.locator('dialog button.row')).toHaveText([
    '等我处理验收资料',
    '等我处理核对名单',
    '等我处理更新提纲',
    '等我处理回顾上次会议',
  ])
})

test('修改后保留历史卡片，仍按原编号打开现状', async ({ page }) => {
  const db = workspace()
  const item = db.review!.items[0]!
  const task = db.tasks.find((t) => t.id === item.id)!
  item.revision = ++task.revision
  item.title = task.title = '已修订的验收资料'
  item.next = '核对附录'
  task.properties = { 下一步: item.next }
  await page.evaluate((data) => localStorage.setItem('fixture', JSON.stringify(data)), db)
  await page.reload()
  const reply = page.locator('#message-2')
  await expect(reply.locator('.overview-history')).toContainText('回答时的记录')
  await expect(reply).toContainText('检查签字页')
  await expect(reply).not.toContainText('核对附录')
  await reply.locator('.askLine').first().click()
  await expect(page.locator('#viewer h1').first()).toHaveText(task.title)
  await page.keyboard.press('Escape')
  await reply.getByRole('button', { name: /查看当前待办/ }).click()
  await expect(page.locator('dialog button.row').first()).toHaveText('等我处理' + task.title)
})

test('日程结束后重新读取当前顺序，旧回答仍保留原日期', async ({ page }) => {
  const db = workspace()
  const time = await page.evaluate((when) => new Date(when).getTime(), fixture.validThrough)
  db.messages[1]!.created = time / 1000
  await page.clock.setFixedTime(time)
  await page.evaluate((data) => localStorage.setItem('fixture', JSON.stringify(data)), db)
  await page.reload()
  const reply = page.locator('#message-2')
  await expect(reply.locator('.askLine')).toHaveCount(3)
  await expect(reply.locator('.overview-history')).toHaveCount(0)
  // The next host read sees the event as past and a different third task.
  db.review!.order = [1, 3, 2, 4]
  db.review!.validThrough = null
  db.review!.items[2] = {
    id: 2,
    revision: 1,
    title: '回顾上次会议',
    next: '',
    reason: 'recent',
    date: null,
  }
  await page.evaluate((next) => {
    const host = (
      window as unknown as {
        __TAURI_INTERNALS__: { invoke: (command: string, ...args: unknown[]) => Promise<unknown> }
      }
    ).__TAURI_INTERNALS__
    const invoke = host.invoke
    host.invoke = (command, ...args) =>
      command === 'workspace' ? Promise.resolve(next) : invoke(command, ...args)
  }, db)
  await page.clock.setFixedTime(time + 60_000)
  await page.evaluate(() => window.dispatchEvent(new Event('focus')))
  await expect(reply.locator('.overview-history')).toBeVisible()
  await expect(reply.locator('.askLine').last()).toContainText('更新提纲')
  await expect(reply.locator('.askLine').last()).toContainText('11:00')
  await reply.getByRole('button', { name: /查看当前待办/ }).click()
  await expect(page.locator('dialog button.row').nth(2)).toContainText('回顾上次会议')
})

test('旧回执保留原文，不附加今天的卡片', async ({ page }) => {
  const db = workspace()
  const answer = db.messages[1]!
  delete answer.run!.overview
  answer.body = '有 4 件事等你处理。\nU-004 · 当时的决定'
  await page.evaluate((data) => localStorage.setItem('fixture', JSON.stringify(data)), db)
  await page.reload()
  const reply = page.locator('#message-2')
  await expect(reply).toContainText('当时的决定')
  await expect(reply.locator('.overview-history')).toBeVisible()
  await expect(reply.locator('.askLine')).toHaveCount(0)
})
