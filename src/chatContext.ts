export function mentionAt(value: string, caret: number) {
  const hit = /(?:^|[\s，、。（(\u3400-\u9fff])[@＠]([^@＠\s，。！？、]{0,50})$/.exec(
    value.slice(0, caret),
  )
  if (!hit) return
  const query = hit[1]!
  return { start: caret - query.length - 1, end: caret, query }
}

export async function textExcerpt(file: File) {
  if (
    !file.size ||
    file.name.startsWith('.') ||
    /(?:\.p(?:em|12|fx)$|\.key$|^id_(?:rsa|ed25519)|credential|secret|password|private_key|keychain|token\.json|\.env$|\.(?:kdbx|der|jks)$)/i.test(
      file.name,
    )
  )
    throw Error('file')
  const bytes = await file.slice(0, 24000).arrayBuffer()
  const text = new TextDecoder('utf-8', { fatal: true }).decode(bytes, {
    stream: file.size > 24000,
  })
  if (text.includes('\0') || !text.trim()) throw Error('file')
  return file.name + '\n' + text.slice(0, 5000) + (text.length > 5000 ? '…' : '')
}
