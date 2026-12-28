import { test, expect } from './fixture'
import { empty } from '../../src/domain'

test('Viewer keeps the draft while moving between a task, a file and a sandboxed page', async ({
  page,
}) => {
  const db = empty()
  const created = 1716200000
  db.tasks.push({
    id: 1,
    title: 'Review launch notes',
    status: 'active',
    source: 1,
    updated: created,
    pinned: false,
    space: null,
    revision: 1,
    parent: null,
    archived: false,
    description: 'Ready for review',
  })
  db.messages.push({
    id: 1,
    role: 'user',
    task: 1,
    receipt: null,
    undone: false,
    created,
    body: 'Review https://example.org/notes。',
  })
  db.comments.push({ id: 1, task: 1, body: 'Check the web page.', created, role: 'user' })
  db.docs.push({
    id: 1,
    task: 1,
    body: 'Public launch notes',
    kind: '文档',
    title: 'Launch.md',
    created,
  })
  await page.evaluate((state) => localStorage.setItem('fixture', JSON.stringify(state)), db)
  let requests = 0
  await page.route('https://example.org/**', async (route) => {
    requests++
    await route.fulfill({
      contentType: 'text/html',
      body: '<main>Preview</main><script>document.body.textContent="unexpected"</script>',
    })
  })
  await page.reload()
  const input = page.getByLabel('对话输入')
  await input.fill('我的草稿')
  const viewer = page.locator('#viewer')
  await page.locator('#main .tasklink').first().click()
  await expect(viewer).toContainText('Check the web page.')
  await expect(input).toBeEditable()
  await viewer.getByText('Launch.md').click()
  await expect(viewer).toContainText('Public launch notes')
  expect(requests).toBe(0)
  await page.locator('#main .page-link').click()
  await expect(viewer.locator('iframe')).toHaveAttribute('sandbox', '')
  await expect(viewer.locator('iframe')).toHaveAttribute('referrerpolicy', 'no-referrer')
  await expect(page.frameLocator('#viewer iframe').locator('main')).toHaveText('Preview')
  await viewer.getByLabel('返回', { exact: true }).click()
  await expect(viewer).toContainText('Public launch notes')
  await viewer.getByLabel('返回', { exact: true }).click()
  await expect(viewer).toContainText('Check the web page.')
  await page.setViewportSize({ width: 940, height: 630 })
  await expect(input).toHaveValue('我的草稿')
  expect(await viewer.evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(1)
  expect(
    await page.locator('#main').evaluate((el) => el.scrollWidth - el.clientWidth),
  ).toBeLessThanOrEqual(1)
  await page.keyboard.press('Escape')
  await expect(viewer).toHaveCount(0)
  await expect(input).toHaveValue('我的草稿')
})

test('Open a task alongside chat with the smallest supported window', async ({ page }) => {
  await page.getByText('查看示例').click()
  await page.locator('.askLine').first().click()
  const viewer = page.locator('#viewer')
  await expect(viewer).toBeVisible()
  if (process.env.UMI_SHOTS) await page.screenshot({ path: '.tools/viewer.png' })
  await page.setViewportSize({ width: 940, height: 630 })
  await page.getByRole('separator', { name: '调整侧栏宽度' }).press('End')
  await expect(page.getByLabel('对话输入')).toBeEditable()
  if (process.env.UMI_SHOTS) await page.screenshot({ path: '.tools/viewer-small.png' })
  for (const selector of ['#viewer .reading-body', '#main', '#composer']) {
    expect(
      await page.locator(selector).evaluate((el) => el.scrollWidth - el.clientWidth),
    ).toBeLessThanOrEqual(1)
  }
})

test('A sent file keeps its original text after a library revision', async ({ page }) => {
  const db = empty()
  db.messages.push({
    id: 1,
    role: 'user',
    task: null,
    receipt: null,
    undone: false,
    created: 1716200000,
    body: 'Read this\n\n引用资料《Letter.md》\nFirst revision',
  })
  db.docs.push({
    id: 1,
    task: null,
    body: 'New revision',
    kind: '文档',
    title: 'Letter.md',
    created: 1716200001,
  })
  await page.evaluate((state) => localStorage.setItem('fixture', JSON.stringify(state)), db)
  await page.reload()
  await page.getByRole('button', { name: 'Letter.md' }).click()
  await expect(page.locator('#viewer')).toContainText('First revision')
  await expect(page.locator('#viewer')).not.toContainText('New revision')
})

test('Both dividers protect chat and release selection after dragging', async ({ page }) => {
  await page.getByText('查看示例').click()
  await page.locator('.askLine').first().click()
  const left = page.getByRole('separator', { name: '调整侧栏宽度' })
  const right = page.getByRole('separator', { name: '调整查看器宽度' })
  const chat = page.locator('#workspace')
  const draft = page.getByLabel('对话输入')
  await draft.fill('保留这条草稿')
  const viewer = page.locator('#viewer')
  const initial = (await viewer.boundingBox())!.width
  await right.hover()
  await page.mouse.down()
  await page.mouse.move(110, 370, { steps: 10 })
  await expect(page.locator('html')).toHaveAttribute('data-pane-drag', '')
  await page.mouse.up()
  await expect(page.locator('html')).not.toHaveAttribute('data-pane-drag', '')
  expect(await page.evaluate(() => window.getSelection()?.toString())).toBe('')
  expect((await viewer.boundingBox())!.width).toBeGreaterThan(initial)
  expect((await chat.boundingBox())!.width).toBeGreaterThanOrEqual(420)
  await right.press('Home')
  await left.press('End')
  await right.press('End')
  await expect(left).toHaveAttribute('aria-valuenow', '384')
  expect((await chat.boundingBox())!.width).toBe(420)
  if (process.env.UMI_SHOTS) await page.screenshot({ path: '.tools/resize.png' })
  await page.setViewportSize({ width: 940, height: 660 })
  expect((await chat.boundingBox())!.width).toBeGreaterThanOrEqual(420)
  expect((await viewer.boundingBox())!.width).toBeGreaterThanOrEqual(300)
  await page.setViewportSize({ width: 1280, height: 800 })
  await expect(left).toHaveAttribute('aria-valuenow', '384')
  await left.dblclick()
  await right.dblclick()
  await expect(right).toHaveAttribute('aria-valuenow', String(initial))
  await expect(draft).toHaveValue('保留这条草稿')
})
