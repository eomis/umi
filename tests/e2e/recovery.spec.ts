import { test, expect } from './fixture'
import { empty } from '../../src/domain'
test('中断后不重发，提醒可确认，手动重试保留原文', async ({ page }) => {
  const db = empty()
  db.messages = [
    {
      role: 'user',
      body: '帮我看看内测计划还有哪些待办',
      created: 1000,
      id: 1,
      task: null,
      receipt: null,
      undone: false,
    },
  ]
  db.pending = [
    {
      id: 7,
      input: 1,
      lane: 0,
      attempt: 1,
      state: 'interrupted',
      source: 'Ollama',
      stage: '判断输入',
    },
  ]
  db.dates = [
    { id: 1, kind: '提醒', day: '2020-01-01', time: '12:00', title: '准备材料', task: null },
  ]
  await page.evaluate((db) => {
    localStorage.setItem('fixture', JSON.stringify(db))
    localStorage.setItem('umi.provider', JSON.stringify({ type: 'ollama', model: '本机模型' }))
  }, db)
  await page.reload()
  const bell = page.getByLabel('提醒与进展', { exact: true })
  await expect(bell.locator('.alert-count')).toHaveText('2')
  await expect(bell).toHaveAccessibleDescription('2 条动态')
  await page.locator('.alert-button').click()
  const dialog = page.getByRole('dialog')
  await expect(dialog).toContainText('上次处理已中断')
  if (process.env.UMI_SHOTS) {
    await dialog.evaluate((el) => Promise.all(el.getAnimations().map((a) => a.finished)))
    await page.screenshot({ path: '.tools/recovery.png' })
  }
  await page.getByLabel('已知晓 准备材料').click()
  await expect(dialog).not.toContainText('准备材料')
  await dialog.getByRole('button', { name: /重试/ }).click()
  await expect(dialog).toContainText('暂时没有')
  await page.keyboard.press('Escape')
  await page.reload()
  await expect(page.getByText('模拟的回复')).toHaveCount(1)
  await expect(page.getByText('帮我看看内测计划还有哪些待办')).toBeVisible()
  await expect(bell.locator('.alert-count')).toHaveCount(0)
  await expect(bell).toHaveAccessibleName('提醒与进展')
  await expect(bell.locator('svg')).toBeVisible()
  await expect(bell).toHaveAccessibleDescription('暂无动态')
})
test('最小窗口内服务地址报错可见，日期和时间控件并排', async ({ page }) => {
  await page.setViewportSize({ width: 940, height: 630 })
  await page.getByRole('button', { name: '设置', exact: true }).click()
  await page.getByRole('button', { name: '添加服务' }).click()
  await page.getByLabel('服务类型').selectOption('openai')
  const url = page.getByLabel('服务地址')
  await url.fill('http://example.test/v1')
  await expect(url).toHaveAttribute('aria-invalid', 'true')
  await expect(url).toHaveCSS('border-top-color', 'rgb(166, 62, 50)')
  await expect(page.getByLabel('API Key')).toBeDisabled()
  await expect(page.getByRole('button', { name: '保存' })).toBeInViewport()
  await url.fill('https://example.test/v1')
  await expect(url).toHaveCSS('border-top-color', 'rgb(102, 102, 102)')
  await page.getByLabel('模型名').fill('my-model')
  await expect(page.getByRole('button', { name: '保存' })).toBeEnabled()
  if (process.env.UMI_SHOTS)
    await page.screenshot({ animations: 'disabled', path: '.tools/service.png' })
  await page.getByRole('button', { name: '取消' }).click()
  await page.getByLabel('返回 UMI').click()
  await page.locator('[data-nav=agenda]').click()
  await page.getByRole('button', { name: '新建日程' }).click()
  const date = page.locator('input[type=date]')
  const time = page.locator('input[type=time]')
  await expect(date).toBeInViewport({ ratio: 1 })
  await expect(time).toBeInViewport({ ratio: 1 })
  // Measure both controls in one frame, even during the dialog entrance animation.
  await expect
    .poll(() =>
      date.evaluate((input) => {
        const a = input.getBoundingClientRect()
        const b = input.closest('form')!.querySelector('input[type=time]')!.getBoundingClientRect()
        return {
          aligned: Math.abs(a.top - b.top) <= 1,
          separate: a.right <= b.left,
          wideEnough: a.width > 180 && b.width > 180,
        }
      }),
    )
    .toEqual({ aligned: true, separate: true, wideEnough: true })
  await expect(page.getByRole('button', { name: '保存' })).toBeInViewport()
})
test('安排执行与普通评论分开，重开后可从铃铛取消', async ({ page }) => {
  await page.evaluate(() =>
    localStorage.setItem('umi.provider', JSON.stringify({ type: 'ollama', model: 'local' })),
  )
  await page.reload()
  await page.setViewportSize({ width: 940, height: 630 })
  await page.locator('[data-nav=tasks]').click()
  await page.getByText('新建事项').click()
  await page.getByLabel('事项标题').fill('春季发布')
  await page.getByText('创建事项').click()
  await page.getByLabel('评论', { exact: true }).fill('整理发布清单')
  await page.getByLabel('安排执行').click()
  const time = page.getByLabel('执行时间')
  await time.fill('2000-01-01T12:00')
  await page.getByText('定时执行', { exact: true }).click()
  await expect(page.getByText(/请选择未来的时间/).first()).toBeVisible()
  const next = new Date(Date.now() + 3600000)
  await time.fill(
    new Date(next.getTime() - next.getTimezoneOffset() * 60000).toISOString().slice(0, 16),
  )
  await time.blur()
  await expect(page.getByText(/请选择未来的时间/)).toHaveCount(0)
  await page
    .locator('#commentBox')
    .evaluate((el) => Promise.all(el.getAnimations({ subtree: true }).map((a) => a.finished)))
  if (process.env.UMI_SHOTS) await page.screenshot({ path: '.tools/job.png' })
  await page.getByText('定时执行', { exact: true }).click()
  await expect(page.getByText(/等待执行/)).toBeVisible()
  await expect(page.getByText('已处理评论')).toHaveCount(0)
  await page.reload()
  await page.locator('.alert-button').click()
  await expect(page.getByText('执行队列')).toBeVisible()
  await page.getByText('取消执行').click()
  await expect(page.getByText('执行队列')).toHaveCount(0)
})
