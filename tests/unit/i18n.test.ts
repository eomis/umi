import { expect, it } from 'vitest'
import en from '../../src/i18n/en.json'
import zh from '../../src/i18n/zh-CN.json'
import { language, label, tr, systemReply, systemComment } from '../../src/i18n'
import { states } from '../../src/domain'
it('keeps both catalogs aligned and localized labels reactive', () => {
  expect(Object.keys(en).sort()).toEqual(Object.keys(zh).sort())
  expect(Object.values(en).join('')).not.toMatch(/\p{Script=Han}/u)
  try {
    language.value = 'zh-CN'
    expect(tr('chat')).toBe('对话')
    expect(states.mine).toBe('等我处理')
    language.value = 'en'
    expect(states.mine).toBe('Needs my input')
    expect(label('提醒')).toBe('Reminder')
    expect(systemReply('有 2 件事等你处理。另有 1 件正在进行。')).toContain('2 tasks')
    expect(systemReply('原始消息')).toBe('原始消息')
  } finally {
    language.value = 'system'
  }
})

it('localizes host check-ins and task choices without altering quoted text', () => {
  const body =
    '跟进「访谈」 · 等待中\n下一步 · 收集建议\n清单还有 1 项，第一项是「归档」。\n还有 2 件子事项未完成。'
  try {
    language.value = 'en'
    const check = systemComment({ role: 'assistant', body })
    expect(check).toContain('Follow-up · 访谈 · Waiting')
    expect(check).toContain('Next step · 收集建议')
    expect(check).toContain('First item · 归档')
    expect(check).toContain('Open subtasks · 2')
    expect(systemComment({ role: 'user', body })).toBe(body)
    expect(systemComment({ role: 'assistant', body, run: {} })).toBe(body)
    expect(systemReply('请确认事项编号。\nU-001 · 访谈')).toContain(
      'Reply with its number.\nU-001 · 访谈',
    )
    expect(systemReply('有 1 件事等你处理。\nU-001 · 访谈')).toBe(
      'One task needs your attention.\nU-001 · 访谈',
    )
    language.value = 'zh-CN'
    expect(systemComment({ role: 'assistant', body })).toBe(body)
  } finally {
    language.value = 'system'
  }
})
