import { test, expect } from './fixture'
import { empty } from '../../src/domain'
const created = Math.floor(Date.now() / 1000)
const report = [
  '## 时间花在哪里',
  '冷启动比热启动多花 **2.4 秒**，差值与索引耗时一致。',
  '| 环节 | 冷启动 | 热启动 |\n|:---|---:|---:|\n| 索引 | 2,500 ms | 100 ms |\n| 其他 | 700 ms | 700 ms |\n| 总计 | 3,200 ms | 800 ms |',
  '## 建议改动',
  '1. 优先显示窗口和最近打开的内容。\n2. 第一次搜索时再加载 \x60index.db\x60。',
  '> 留意第一次搜索的延迟。必要时可以在窗口空闲后预热索引。',
  '## 如何验证',
  '\x60\x60\x60ts\nawait measureStartup({ cold: true })\n\x60\x60\x60',
  '每种情况跑五次，对比中位数。',
].join('\n\n')
function fixture() {
  const db = empty()
  db.messages = [
    {
      id: 1,
      role: 'user',
      created,
      body: '这次启动为什么变慢了？帮我整理一下测试数据。',
      task: null,
      receipt: null,
      undone: false,
    },
    {
      id: 2,
      role: 'assistant',
      created,
      body: '慢在**加载索引**。两次启动差了 2.4 秒，其他环节耗时一样。我建议先把索引加载推迟到第一次搜索。',
      task: null,
      receipt: null,
      undone: false,
      run: { document: 3, source: 'local', input: 1, elapsed: 4000, outcome: '生成事项资料' },
    },
  ]
  db.docs = [{ id: 3, title: '冷启动耗时分析', kind: '文档', created, body: report, task: null }]
  return db
}
test('The summary and its document survive reload, copy, narrow layout and navigation', async ({
  page,
  context,
}) => {
  await context.grantPermissions(['clipboard-write', 'clipboard-read'])
  await page.evaluate((db) => localStorage.setItem('fixture', JSON.stringify(db)), fixture())
  await page.reload()
  await expect(page.locator('.agent-bubble strong')).toHaveText('加载索引')
  await expect(page.locator('#main')).not.toContainText('如何验证')
  await page.getByLabel('对话输入').fill('第一次搜索会慢多少？')
  const card = page.locator('.reply-file')
  await card.click()
  const viewer = page.locator('#viewer')
  await expect(viewer.locator('table tbody tr')).toHaveCount(3)
  await expect(viewer.locator('li')).toHaveCount(2)
  await expect(viewer.locator('blockquote')).toHaveCount(1)
  await expect(viewer.locator('h3').last()).toHaveText('如何验证')
  await viewer.getByRole('button', { name: '复制代码' }).click()
  // Windows exposes clipboard text with CRLF even when the source uses LF.
  const clipboard = async () =>
    (await page.evaluate(() => navigator.clipboard.readText())).replaceAll('\r\n', '\n')
  await expect.poll(clipboard).toContain('measureStartup')
  await viewer.getByRole('button', { name: '复制全文' }).click()
  await expect.poll(clipboard).toBe(report)
  if (process.env.UMI_SHOTS)
    await page.screenshot({ animations: 'disabled', path: '.tools/answer.png' })
  await page.setViewportSize({ width: 940, height: 660 })
  await page.getByRole('separator', { name: '调整查看器宽度' }).press('Home')
  for (const target of [viewer.locator('.reading-body'), page.locator('#main')]) {
    expect(await target.evaluate((el) => el.scrollWidth - el.clientWidth)).toBeLessThanOrEqual(1)
  }
  await viewer.getByRole('button', { name: '关闭' }).click()
  await expect(page.getByLabel('对话输入')).toHaveValue('第一次搜索会慢多少？')
  await page.reload()
  await expect(card).toBeVisible()
})
test('A local analysis opens as a read-only result and cannot load images or render HTML', async ({
  page,
}) => {
  const db = fixture()
  const m = db.messages[1]!
  delete m.run
  db.docs = []
  m.body =
    '瓶颈是索引。\n\n# 启动报告\n\n' +
    report +
    '\n\n<img src="https://example.org/x" onerror="alert(1)">\n\n![remote](https://example.org/image) [unsafe](javascript:alert) [ref](https://example.org/guide)'
  const requests: string[] = []
  await page.route('https://example.org/**', (r) => {
    requests.push(r.request().url())
    return r.abort()
  })
  await page.evaluate((db) => localStorage.setItem('fixture', JSON.stringify(db)), db)
  await page.reload()
  await expect(page.locator('.agent-bubble')).toHaveText('瓶颈是索引。')
  await page.locator('.reply-file').click()
  const viewer = page.locator('#viewer')
  await expect(viewer.locator('h1')).toHaveText('启动报告')
  await expect(viewer.locator('img,iframe,script,a')).toHaveCount(0)
  await expect(viewer.locator('.md-link')).toHaveCount(1)
  await expect(viewer.locator('.md-link')).toHaveText('ref')
  expect(requests).toEqual([])
  await viewer.locator('.md-link').click()
  await expect(viewer.locator('iframe')).toHaveAttribute('src', 'https://example.org/guide')
})

test('Old long replies retain all paragraphs and ordinary markdown stays in chat', async ({
  page,
}) => {
  const db = fixture()
  const short = '建议先做 **本地备份**。\n\n- 打开 \x60设置\x60\n- 选择「导出」'
  const full = '主要差异在索引。' + '详细数据。'.repeat(185) + '最后的结论。'
  db.messages[1]!.body = short
  delete db.messages[1]!.run
  db.messages.push({ ...db.messages[1]!, id: 3, body: full })
  db.docs = []
  await page.evaluate((db) => localStorage.setItem('fixture', JSON.stringify(db)), db)
  await page.reload()
  const inline = page.locator('#message-2')
  await expect(inline.locator('strong')).toHaveText('本地备份')
  await expect(inline.locator('li')).toHaveCount(2)
  await expect(inline.locator('code')).toHaveText('设置')
  await expect(page.locator('#message-3 .agent-bubble')).toHaveText('主要差异在索引。')
  await page.locator('.reply-file').click()
  await expect(page.locator('#viewer .umi-prose')).toHaveText(full)
})
