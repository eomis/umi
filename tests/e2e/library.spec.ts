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
    const draft = page.locator('dialog textarea')
    if (content === 'old line') await draft.fill('手写正文')
    await page
      .locator('dialog input[type=file]')
      .setInputFiles({ name: 'report.html', mimeType: 'text/html', buffer: Buffer.from(content) })
    if (content === 'old line') {
      await expect(draft).toHaveValue('手写正文')
      await expect(page.locator('dialog bdi')).toContainText('report.html')
      await click('保留正文')
      await expect(draft).toHaveValue('手写正文')
      await page
        .locator('dialog input[type=file]')
        .setInputFiles({ name: 'report.html', mimeType: 'text/html', buffer: Buffer.from(content) })
      await click('替换正文')
    }
    await expect(draft).toHaveValue(content)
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
  const picker = page.locator('dialog input[type=file]')
  const importButton = page.getByRole('button', { name: '导入', exact: true })
  const file = { name: 'review.ics', mimeType: 'text/calendar', buffer: payload }
  await picker.setInputFiles(file)
  await expect(page.getByRole('status')).toContainText('待新增 1')
  await importButton.click()
  await expect(page.getByRole('status')).toContainText('已添加 1')
  await picker.setInputFiles(file)
  await expect(page.getByRole('status')).toContainText('重复 1')
  await expect(importButton).toBeDisabled()
  await page.getByRole('button', { name: '关闭', exact: true }).click()
  await page.reload()
  await page.keyboard.press('Control+k')
  await page.getByRole('searchbox').fill('Follow-up')
  await expect(page.locator('dialog .row')).toHaveCount(1)
  await page.getByRole('searchbox').press('Enter')
  await expect(page.locator('dialog input[type=time]')).toHaveValue('09:15')
})

test('mixed calendar preview counts only accepted keys and selects the first new date', async ({
  page,
}) => {
  await page.getByRole('button', { name: '日程', exact: true }).click()
  const pick = async (events: string[][]) => {
    await page.getByLabel('导入或导出 iCalendar').click()
    const content = [
      'BEGIN:VCALENDAR',
      'VERSION:2.0',
      ...events.flatMap(([uid, title, start, rule]) => [
        'BEGIN:VEVENT',
        'UID:' + uid,
        'SUMMARY:' + title,
        'DTSTART:' + start,
        ...(rule ? [rule] : []),
        'END:VEVENT',
      ]),
      'END:VCALENDAR',
    ]
    await page.locator('dialog input[type=file]').setInputFiles({
      name: 'mixed.ics',
      mimeType: 'text/calendar',
      buffer: Buffer.from(content.join('\r\n')),
    })
    await expect(page.locator('dialog bdi')).toHaveText('mixed.ics')
  }
  const old = ['a', 'Existing', '20281204T091500']
  const input = [
    old,
    ['a', 'Moved', '20290201T093000'],
    ['b', 'Existing', old[2]!],
    ['b', 'Review', '20290306T140000'],
    ['b', 'Later', '20290307T150000'],
    ['c', 'Review', '20290306T140000'],
    ['d', 'Recurring', '20290401T090000', 'RRULE:FREQ=DAILY'],
  ]
  const submit = page.getByRole('button', { name: '导入', exact: true })
  const dismiss = page.getByRole('button', { name: '关闭', exact: true })
  await pick([old])
  await submit.click()
  await expect(page.getByRole('status')).toContainText('已添加 1')
  await dismiss.click()
  await pick(input)
  await expect(page.getByRole('status')).toContainText(/待新增 1\s*重复 5\s*不支持 1/)
  await expect(page.locator('dialog time').first()).toContainText('2029-03-06 14:00')
  await submit.click()
  await expect(page.getByRole('status')).toContainText('已添加 1 · 重复 5 · 不支持 1')
  await dismiss.click()
  await expect(page.getByLabel('2029-03-06', { exact: true })).toHaveAttribute(
    'aria-pressed',
    'true',
  )
  await expect(page.locator('.cal-list .event')).toContainText('Review')
  await page.getByLabel('2029-03-09', { exact: true }).click()
  await pick(input)
  await expect(page.getByRole('status')).toContainText(/待新增 0\s*重复 6\s*不支持 1/)
  await expect(submit).toBeDisabled()
  await dismiss.click()
  await expect(page.getByLabel('2029-03-09', { exact: true })).toHaveAttribute(
    'aria-pressed',
    'true',
  )
})

test('identical comments expose their parent and follow focus, arrows, click and Escape', async ({
  page,
}) => {
  const draft = page.getByLabel('对话输入')
  const comment = page.getByLabel('评论', { exact: true })
  const search = page.getByRole('searchbox')
  const hits = page.getByRole('listbox', { name: '搜索' }).getByRole('option')
  const close = page.getByRole('button', { name: '关闭', exact: true })
  for (const title of ['北区验收', '南区验收']) {
    await draft.fill(title)
    await draft.press('Enter')
    await page.locator('.message.me').last().hover()
    await page.getByLabel('转为事项').last().click()
    await page.getByText('创建事项').click()
    await comment.fill('共同的验收结论')
    await page.getByText('发表评论').click()
    await expect(page.locator('article.comment')).toContainText('共同的验收结论')
    await close.click()
  }
  await page.keyboard.press('Control+k')
  await search.fill('共同的验收结论')
  await expect(hits).toHaveCount(2)
  await expect(hits.first()).toHaveAccessibleName(/U-002.*南区验收/)
  await expect(hits.last()).toHaveAccessibleName(/U-001.*北区验收/)
  await search.press('ArrowDown')
  await expect(search).toHaveAttribute('aria-activedescendant', 'hit-1')
  await expect(hits.last()).toHaveAttribute('aria-selected', 'true')
  await hits.first().focus()
  await page.keyboard.press('Tab')
  await expect(hits.last()).toBeFocused()
  await expect(hits.and(page.locator('[aria-selected=true]'))).toHaveId('hit-1')
  await page.keyboard.press('ArrowUp')
  await expect(hits.first()).toBeFocused()
  await expect(hits.and(page.locator('[aria-selected=true]'))).toHaveId('hit-0')
  await page.keyboard.press('ArrowDown')
  await page.keyboard.press('Enter')
  await expect(page.getByRole('heading', { name: '北区验收', exact: true })).toBeVisible()
  await comment.fill('保留这条草稿')
  await comment.press('Control+k')
  await search.fill('共同')
  await search.press('Escape')
  await expect(comment).toBeFocused()
  await expect(comment).toHaveValue('保留这条草稿')
  await comment.press('Control+k')
  await search.fill('共同')
  await hits.first().click()
  await expect(page.getByRole('heading', { name: '南区验收', exact: true })).toBeVisible()
})
