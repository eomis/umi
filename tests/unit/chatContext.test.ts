import { expect, it } from 'vitest'
import { mentionAt, textExcerpt } from '../../src/chatContext'

it('matches the mention at the caret but not an email address', () => {
  expect(mentionAt('看@项目 的更新', 4)).toEqual({ start: 1, end: 4, query: '项目' })
  expect(mentionAt('＠', 1)?.query).toBe('')
  expect(mentionAt('foo@bar', 7)).toBeUndefined()
})
it('only excerpts readable text attachments', async () => {
  expect(await textExcerpt(new File(['hello'], 'notes.txt'))).toBe('notes.txt\nhello')
  for (const file of [
    new File(['abc'], '.env'),
    new File(['xyz'], 'private.key'),
    new File(['\0'], 'data.bin'),
  ])
    await expect(textExcerpt(file)).rejects.toThrow()
})
