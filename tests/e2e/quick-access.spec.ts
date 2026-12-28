import { test, expect } from './fixture'
import { story } from '../../src/example'
test('全局搜索先列最近事项，筛选范围和键盘选择保持同步', async ({ page }) => {
  await page.getByText('查看示例').click()
  await expect(page.getByText('退出示例')).toBeVisible()
  await page.keyboard.press('Control+k')
  const dialog = page.getByRole('dialog', { name: '搜索' })
  const input = dialog.getByRole('searchbox')
  await expect(input).toBeFocused()
  await expect(dialog.getByRole('heading', { name: '最近事项' })).toBeVisible()
  const options = dialog.getByRole('option')
  expect(await options.count()).toBeLessThanOrEqual(5)
  await input.fill('Windows')
  await expect(options.first()).toContainText('Windows')
  await expect(dialog.getByRole('heading', { name: '最近事项' })).toHaveCount(0)
  if (process.env.UMI_SHOTS)
    await page.screenshot({ animations: 'disabled', path: '.tools/global-search.png' })
  await dialog.getByRole('button', { name: '对话', exact: true }).click()
  await expect(input).toBeFocused()
  await expect(options.first()).toHaveAccessibleName(/对话/)
  await input.fill('没有这条结果-123')
  await expect(dialog.getByText('没有找到相关内容')).toBeVisible()
  await input.press('Escape')
  await expect(dialog).toHaveCount(0)
})
test('头像摘要提供当前模型、未读和处理记录，其他页面不重复入口', async ({ page }) => {
  const db = story()
  db.comments = [{ id: 50, task: 1, role: 'assistant', body: '已更新窗口布局', created: 2000 }]
  db.messages.push({
    id: 500,
    task: 2,
    receipt: null,
    undone: false,
    role: 'assistant',
    body: '整理进度',
    created: Math.max(...db.messages.map((m) => m.created), 2000) + 1,
  })
  await page.evaluate((db) => {
    localStorage.setItem('fixture', JSON.stringify(db))
    localStorage.setItem('umi.provider', JSON.stringify({ type: 'ollama', model: 'Gemma' }))
  }, db)
  await page.reload()
  await page.locator('.chat-identity').click()
  const panel = page.getByRole('dialog')
  await expect(panel.locator('.model-row')).toContainText('Gemma')
  await expect(panel.locator('.recent-task').first()).toContainText(
    db.tasks.find((t) => t.id === 2)!.title,
  )
  await expect(panel.getByText('未读事项回复')).toBeVisible()
  await expect(panel.getByText('已更新窗口布局')).toBeVisible()
  await expect(panel.getByText('最近回复')).toHaveCount(0)
  await expect(panel.getByText('连接', { exact: true })).toHaveCount(0)
  await panel.getByRole('button', { name: '设置', exact: true }).click()
  await expect(panel.getByRole('button', { name: '记忆' })).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(panel.getByRole('button', { name: '设置', exact: true })).toBeVisible()
  if (process.env.UMI_SHOTS)
    await page.screenshot({ animations: 'disabled', path: '.tools/unread.png' })
  await panel.locator('.recent-task').first().click()
  await expect(page.locator('#viewer')).toContainText(db.tasks.find((t) => t.id === 2)!.title)
  await page.locator('[data-nav=tasks]').click()
  await expect(page.locator('#top .alert-button')).toHaveCount(0)
  if (process.env.UMI_SHOTS) await page.screenshot({ path: '.tools/board-unread.png' })
  await expect(page.locator('#nav .alert-button, #nav .lucide-bell')).toHaveCount(0)
  await expect(panel.getByRole('button', { name: '设置', exact: true })).toHaveCount(0)
})
