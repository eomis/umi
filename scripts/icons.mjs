// Maintainer-only regeneration. Builds on both platforms use the committed icons.
import { execFileSync } from 'node:child_process'
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

const output = 'src-tauri/icons'
const sizes = [16, 24, 32, 48, 64, 128, 256, 512, 1024]
const source = (size) => (size === 16 ? 'umi-micro' : size <= 32 ? 'umi-compact' : 'umi')
const run = (tool, args) => execFileSync(tool, args, { stdio: 'inherit' })

// Windows accepts PNG images directly inside an ICO directory (256 is encoded as 0).
function ico(layers) {
  const header = Buffer.alloc(6 + layers.length * 16)
  header.writeUInt16LE(1, 2)
  header.writeUInt16LE(layers.length, 4)
  let offset = header.length
  const images = layers.map((size, index) => {
    const png = readFileSync(join(iconset, filename(size)))
    const entry = 6 + index * 16
    header[entry] = header[entry + 1] = size % 256
    header.writeUInt16LE(1, entry + 4)
    header.writeUInt16LE(32, entry + 6)
    header.writeUInt32LE(png.length, entry + 8)
    header.writeUInt32LE(offset, entry + 12)
    offset += png.length
    return png
  })
  return Buffer.concat([header, ...images])
}

const dir = mkdtempSync(join(tmpdir(), 'umi-artwork-'))
const iconset = join(dir, 'UMI.iconset')
const filename = (size) => `icon_${size}x${size}.png`
try {
  // Larger eye apertures preserve the two dots in browser tabs and OS menus.
  const tile = readFileSync('public/umi.svg', 'utf8')
  const compact = readFileSync('public/umi-mark-compact.svg', 'utf8')
  const face = compact.match(/<path [^>]+\/>/)?.[0]
  if (!face || !tile.includes('<rect ')) throw new Error('Missing UMI artwork')
  const small = tile.replace(/<path [^>]+\/>/, face)
  writeFileSync('public/umi-compact.svg', small)
  writeFileSync(
    'public/umi-micro.svg',
    small.replace('translate(12 12) scale(.8)', 'translate(9 9) scale(.85)'),
  )
  mkdirSync(iconset)
  for (const size of sizes)
    run('rsvg-convert', [
      '-w',
      String(size),
      '-o',
      join(iconset, filename(size)),
      `public/${source(size)}.svg`,
    ])
  writeFileSync(join(output, 'icon.ico'), ico([16, 24, 32, 48, 64, 256]))
  for (const [size, name] of [
    [32, '32x32'],
    [128, '128x128'],
    [256, '128x128@2x'],
    [512, 'icon'],
  ])
    copyFileSync(join(iconset, filename(size)), join(output, name + '.png'))
  if (process.platform === 'darwin') {
    const points = [16, 32, 128, 256, 512]
    for (const size of points)
      copyFileSync(join(iconset, filename(size * 2)), join(iconset, `icon_${size}x${size}@2x.png`))
    for (const size of sizes.filter((n) => !points.includes(n)))
      rmSync(join(iconset, filename(size)))
    run('iconutil', ['-c', 'icns', iconset, '-o', join(output, 'icon.icns')])
  } else console.warn('Regenerate icon.icns on macOS before shipping.')
} finally {
  rmSync(dir, { recursive: true, force: true })
}
