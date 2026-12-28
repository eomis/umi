import { test, expect } from './fixture'

test('Ctrl+K selects an older comment and opens its exact location', async ({ page }) => {
  const draft = page.getByLabel('对话输入')
  await draft.fill('安排评审')
  await draft.press('Enter')
  await page.locator('.message.me').hover()
  await page.getByLabel('转为事项').click()
  await page.getByText('创建事项').click()
  for (const body of ['first reference', 'second reference', 'third', 'fourth']) {
    await page.getByLabel('评论', { exact: true }).fill(body)
    await page.getByText('发表评论').click()
    await expect(page.locator('article.comment').last()).toContainText(body)
  }
  await page.getByRole('button', { name: '关闭', exact: true }).click()
  await page.keyboard.press('Control+k')
  await page.getByRole('searchbox').fill('reference')
  await page.getByRole('searchbox').press('ArrowDown')
  await page.getByRole('searchbox').press('Enter')
  await expect(page.locator('article.comment').first()).toContainText('first reference')
  await expect(page.locator('article.comment').first()).toBeInViewport()
})
test('local text stays inert and can be compared from search', async ({ page }) => {
  const click = (name: string) => page.getByRole('button', { name, exact: true }).last().click()
  await click('资料')
  for (const content of ['old line', '<script>alert(1)</script>']) {
    await click('添加资料')
    await page
      .locator('dialog input[type=file]')
      .setInputFiles({ name: 'report.html', mimeType: 'text/html', buffer: Buffer.from(content) })
    await click('保存')
    await expect(page.locator('dialog')).toHaveCount(0)
  }
  await page.keyboard.press('Control+k')
  await page.getByRole('searchbox').fill('alert')
  await page.getByRole('searchbox').press('Enter')
  await expect(page.locator('dialog pre')).toContainText('<script>')
  await expect(page.locator('dialog script')).toHaveCount(0)
  await page.locator('dialog select').selectOption({ index: 1 })
  await expect(page.locator('.diff .removed')).toContainText('old line')
  await expect(page.locator('.diff .added')).toContainText('alert')
})
test('calendar imports once and survives a reload', async ({ page }) => {
  await page.getByRole('button', { name: '日程', exact: true }).click()
  await page.getByLabel('导入或导出 iCalendar').click()
  const payload = Buffer.from(
    [
      'BEGIN:VCALENDAR',
      'VERSION:2.0',
      'BEGIN:VEVENT',
      'UID:local-review',
      'SUMMARY:Follow-up',
      'DTSTART:20280104T091500',
      'END:VEVENT',
      'END:VCALENDAR',
    ].join('\r\n'),
  )
  for (const count of [1, 0]) {
    await page
      .locator('dialog input[type=file]')
      .setInputFiles({ name: 'review.ics', mimeType: 'text/calendar', buffer: payload })
    await page.getByRole('button', { name: '导入', exact: true }).click()
    await expect(page.getByRole('status')).toContainText('已添加 ' + count)
  }
  await page.getByRole('button', { name: '关闭', exact: true }).click()
  await page.reload()
  await page.keyboard.press('Control+k')
  await page.getByRole('searchbox').fill('Follow-up')
  await expect(page.locator('dialog .row')).toHaveCount(1)
  await page.getByRole('searchbox').press('Enter')
  await expect(page.locator('dialog input[type=time]')).toHaveValue('09:15')
})
