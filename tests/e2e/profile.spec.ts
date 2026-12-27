import { test, expect } from './fixture'
import { empty } from '../../src/domain'

test('核对观察依据、清除、关闭学习、重开和筛选', async ({ page }) => {
  const w = empty()
  w.messages = [
    '先给结论，再说细节。',
    '把结论放在开头。',
    '回复请先给结论。',
    '这份周报用表格对比。',
    '交付文档要用表格对比。',
  ].map((body, i) => ({
    role: 'user',
    body,
    id: i + 1,
    created: Math.floor(Date.UTC(2026, 11, 12 + i * 3, 3) / 1000),
    receipt: null,
    task: null,
    undone: false,
  }))
  w.patterns = [{ id: 4, body: '用表格对比', category: 'memory', evidence: [4, 5] }]
  w.memories = [
    {
      id: 1,
      body: '先给结论，再展开细节。',
      category: 'memory',
      message: 3,
      evidence: [1, 2, 3],
      usage: 'relevant',
    },
    {
      id: 2,
      body: '周三晚上留给家人，不安排会议。',
      category: 'user',
      message: null,
      usage: 'always',
    },
    { id: 3, body: '每周整理一次阅读笔记。', category: 'user', message: null, usage: 'paused' },
  ]
  await page.evaluate((state) => localStorage.setItem('fixture', JSON.stringify(state)), w)
  await page.reload()
  const click = (name: string) => page.getByRole('button', { name, exact: true }).click()
  await click('设置')
  await click('个人与权限')
  await click('管理记忆')
  await page.getByText(/3 条依据/).click()
  await expect(page.locator('.evidence')).toHaveCount(3)
  if (process.env.UMI_SHOTS)
    await page.screenshot({ animations: 'disabled', path: '.tools/profile.png' })
  await page.getByLabel('筛选类别').selectOption('user')
  await expect(page.locator('.memory-entry')).toHaveCount(2)
  await page.getByLabel('搜索记忆').fill('不存在')
  await click('清除筛选')
  await page.getByRole('button', { name: /观察中/ }).click()
  await page.getByText(/2 条依据/).click()
  await expect(page.locator('.evidence')).toHaveCount(2)
  await click('清除观察')
  await click('确认清除')
  await expect(page.getByText('暂无观察')).toBeVisible()
  await page.getByRole('switch', { name: '从对话中学习' }).click()
  await expect(page.getByRole('switch')).not.toBeChecked()
  await page.reload()
  await click('设置')
  await click('记忆')
  await expect(page.getByRole('switch')).not.toBeChecked()
  await expect(page.locator('.memory-entry')).toHaveCount(3)
  await page.getByText(/3 条依据/).click()
  await page.locator('.evidence').first().click()
  await expect(page.getByText('先给结论，再说细节。', { exact: true })).toBeVisible()
})
test('设置各页在最小桌面窗口可访问，返回时保留原页面', async ({ page }) => {
  await page.setViewportSize({ width: 940, height: 630 })
  const click = (name: string) => page.getByRole('button', { name, exact: true }).click()
  await click('事项')
  await click('设置')
  for (const [name, shot] of [
    ['连接', 'compact'],
    ['Agents', 'agents'],
    ['记忆', 'blank'],
    ['个人与权限', 'access'],
  ] as const) {
    await click(name)
    await expect(page.getByRole('heading', { name, exact: true })).toBeVisible()
    expect(
      await page.locator('main').evaluate((el) => el.scrollWidth <= el.clientWidth),
    ).toBeTruthy()
    if (process.env.UMI_SHOTS)
      await page.screenshot({ animations: 'disabled', path: '.tools/' + shot + '.png' })
  }
  await expect(page.getByRole('button', { name: '外观' })).toHaveCount(0)
  await click('修改昵称')
  await page.getByLabel('昵称', { exact: true }).fill('小林')
  await click('保存')
  await expect(page.getByText('小林', { exact: true })).toBeVisible()
  await click('返回 UMI')
  await expect(page.getByRole('button', { name: '新建事项' })).toBeVisible()
  await page.reload()
  await expect(page.locator('.profile svg')).toBeVisible()
  await expect(page.locator('.profile')).not.toContainText('小林')
})

test('原有 CLI 已不在设备上时可退回仅记录，长模型名不挤掉操作', async ({ page }) => {
  await page.setViewportSize({ width: 940, height: 630 })
  await page.evaluate(() =>
    localStorage.setItem(
      'umi.provider',
      JSON.stringify({ type: 'codex', path: '/gone/test', model: 'fake'.repeat(30) }),
    ),
  )
  await page.reload()
  const click = (name: string) => page.getByRole('button', { name, exact: true }).click()
  await click('设置')
  await expect(page.locator('.pref-feature')).toContainText('暂不可用')
  expect(await page.locator('main').evaluate((el) => el.scrollWidth <= el.clientWidth)).toBeTruthy()
  await click('切换到仅记录')
  await click('设置')
  await expect(page.locator('.pref-feature b')).toHaveText('仅记录')
})
