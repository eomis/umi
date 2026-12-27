import { describe, it, expect } from 'vitest'
import { empty, findTasks, itemTitle, sourceName, type Workspace } from '../../src/domain'
const fixture: Workspace = {
  ...empty(),
  tasks: [
    {
      title: '选择布局',
      id: 1,
      revision: 2,
      source: 4,
      status: 'mine',
      updated: 1,
      space: null,
      pinned: false,
      archived: false,
      description: '小窗口',
      parent: null,
    },
    {
      title: '回访',
      id: 2,
      revision: 1,
      source: null,
      status: 'active',
      updated: 2,
      space: null,
      pinned: false,
      archived: false,
      description: '',
      parent: null,
    },
  ],
  comments: [{ role: 'user', id: 3, body: '核对 Keyboard 焦点', task: 1, created: 2 }],
  messages: [
    { receipt: null, task: null, undone: false, id: 4, role: 'user', body: '试试顶栏', created: 1 },
  ],
}
describe('事项检索', () => {
  it.each(['布局', '小窗', ' KEYBOARD ', '顶栏', 'm-1', 'M-001', 'U-001', 'u-1'])(
    '可从 %s 定位事项',
    (q) => {
      expect(findTasks(fixture, q).map((t) => t.id)).toEqual([1])
    },
  )
  it('空查询保持顺序', () => expect(findTasks(fixture, '')).toEqual(fixture.tasks))
  it('没有数据时不自动填充示例', () => expect(findTasks(empty(), '')).toEqual([]))
})
it('转为事项只取第一行并保留字符边界', () => {
  expect(itemTitle('  明天复盘\r\n原话 ')).toBe('明天复盘')
  expect(itemTitle('📖'.repeat(91))).toBe('📖'.repeat(90))
})
it('未启用模型时不冒充模型', () => expect(sourceName(null)).toBe('仅记录'))
