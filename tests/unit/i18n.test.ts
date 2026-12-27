import { expect, it } from 'vitest'
import en from '../../src/i18n/en.json'
import zh from '../../src/i18n/zh-CN.json'
import { language, label, tr, systemReply } from '../../src/i18n'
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
