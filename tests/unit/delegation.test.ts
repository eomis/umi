import { it, expect } from 'vitest'
import { mentionedWorkers } from '../../src/providers'
import type { Worker } from '../../src/domain'
const agent: Worker = {
  enabled: true,
  name: '研究员',
  provider: { type: 'ollama', model: 'local' },
  prompt: '整理访谈',
}
it.each(['研究员 请整理', '> @研究员 仅引用', 'test@研究员.com', '@研究员2', '@研究员-a'])(
  '%s 不构成委派',
  (text) => expect(mentionedWorkers(text, [agent], [agent.provider])).toEqual([]),
)
it('同一条评论中重复点名只提交一次', () => {
  expect(mentionedWorkers('@研究员，@研究员 请整理', [agent], [agent.provider])).toEqual([agent])
})
it('停用或来源已移除时不传送任何内容', () => {
  expect(mentionedWorkers('@研究员', [agent], [])).toEqual([])
  expect(mentionedWorkers('@研究员', [{ ...agent, enabled: false }], [agent.provider])).toEqual([])
})
