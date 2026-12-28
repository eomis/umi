// Maintainer-only regeneration. Builds on both platforms use the committed icons.
import { execFileSync } from 'node:child_process'
import { copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'

import { pose, paths } from '../src/ui/soft.ts'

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
const iconset = join(dir, 'umi.iconset')
const filename = (size) => `icon_${size}x${size}.png`
try {
  // Larger eye apertures preserve the two dots in browser tabs and OS menus.
  const start =
    '<svg xmlns="http://www.w3.org/2000/svg" width="120" height="120" viewBox="0 0 120 120" role="img" aria-label="umi"><title>umi</title>'
  const resting = pose('idle', 0, undefined, true)
  const art = (small = false, scale = 1.2, origin = 0) =>
    `<path fill-rule="evenodd" fill="#19191a" transform="translate(${origin} ${origin}) scale(${scale})" d="${paths(resting, small).join('')}"/>`
  const save = (file, content, header = start) =>
    writeFileSync('public/' + file + '.svg', header + content + '</svg>\n')
  save('umi-mark', art())
  save('umi-nav', art(true))
  save('umi-mark-compact', art(true))
  const word =
    '<g fill="none" stroke="#19191a" stroke-width="19" stroke-linecap="round"><path d="M151 43V72C151 103 199 101 199 69V43M199 44V92M234 92V43M234 65C234 34 272 34 272 61V92M272 65C272 34 310 34 310 61V92M345 44V92"/></g><circle cx="345" cy="16" r="10.6" fill="#19191a"/>'
  save(
    'umi-logo',
    art() + word,
    start.replace('width="120"', 'width="363"').replace('0 0 120 120', '0 0 363 120'),
  )
  const tile = '<rect width="120" height="120" rx="27" fill="#faf9f5"/>'
  save('umi', tile + art(false, 1.04, 8))
  save('umi-compact', tile + art(true, 1.08, 6))
  save('umi-micro', tile + art(true, 1.12, 4))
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
