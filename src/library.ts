export function compareLines(before: string, after: string) {
  const a = before.split('\n'),
    b = after.split('\n')
  const rows: { kind: 'same' | 'added' | 'removed'; text: string }[] = []
  // Avoid quadratic memory for large outputs. Keep common ends in that case.
  let i = 0,
    j = 0
  while (i < a.length && a[i] === b[j]) {
    rows.push({ kind: 'same', text: a[i++]! })
    j++
  }
  let end = a.length,
    last = b.length
  while (end > i && last > j && a[end - 1] === b[last - 1]) {
    end--
    last--
  }
  const width = last - j + 1
  const base = j
  if ((end - i + 1) * width <= 1000000) {
    const matrix = new Uint32Array((end - i + 1) * width)
    const index = (x: number, y: number) => (end - x) * width + y - base
    for (let x = end - 1; x >= i; x--)
      for (let y = last - 1; y >= j; y--) {
        matrix[index(x, y)] =
          a[x] === b[y]
            ? 1 + matrix[index(x + 1, y + 1)]!
            : Math.max(matrix[index(x + 1, y)]!, matrix[index(x, y + 1)]!)
      }
    while (i < end && j < last) {
      if (a[i] === b[j]) {
        rows.push({ kind: 'same', text: a[i++]! })
        j++
      } else if (matrix[index(i + 1, j)]! >= matrix[index(i, j + 1)]!)
        rows.push({ kind: 'removed', text: a[i++]! })
      else rows.push({ kind: 'added', text: b[j++]! })
    }
  }
  while (i < end) rows.push({ kind: 'removed', text: a[i++]! })
  while (j < last) rows.push({ kind: 'added', text: b[j++]! })
  while (i < a.length) rows.push({ kind: 'same', text: a[i++]! })
  return rows
}
export const formats =
  '.txt,.md,.markdown,.csv,.tsv,.json,.log,.html,.xml,.yaml,.yml,.png,.jpg,.jpeg'
export async function readAttachment(file: File) {
  const ext = file.name.slice(file.name.lastIndexOf('.')).toLowerCase()
  if (!formats.split(',').includes(ext) || !file.size) throw Error()
  if (['.png', '.jpg', '.jpeg'].includes(ext)) {
    if (file.size > 3145728) throw Error()
    const prefix = ext === '.png' ? 'data:image/png;base64,' : 'data:image/jpeg;base64,'
    const image = await new Promise<string>((resolve, reject) => {
      const reader = new FileReader()
      reader.onerror = () => reject(Error())
      reader.onload = () => resolve(prefix + String(reader.result).split(',')[1])
      reader.readAsDataURL(file)
    })
    if (!image.startsWith(prefix + (ext === '.png' ? 'iVBORw0KGgo' : '/9j/'))) throw Error()
    return { image, body: file.name, category: '文档' }
  }
  if (file.size > 800000) throw Error()
  const body = new TextDecoder('utf-8', { fatal: true }).decode(await file.arrayBuffer())
  if (!body.trim() || body.includes('\0') || [...body].length > 200000) throw Error()
  return { image: undefined, body, category: ['.csv', '.tsv'].includes(ext) ? '表格' : '文档' }
}
export function previewText(name: string, body: string) {
  if (/\.json$/i.test(name)) {
    try {
      const text = JSON.stringify(JSON.parse(body), null, 2)
      if (text.length < 400000) return text
    } catch {
      /* Preserve malformed JSON as plain text. */
    }
  }
  return body
}
