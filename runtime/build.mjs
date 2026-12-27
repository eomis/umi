import { build } from 'esbuild'
import { fileURLToPath } from 'node:url'
import { resolve } from 'node:path'
const root = fileURLToPath(new URL('../', import.meta.url))
await build({
  absWorkingDir: root,
  entryPoints: ['runtime/pi.js'],
  bundle: true,
  platform: 'neutral',
  target: 'es2022',
  format: 'iife',
  minify: true,
  outfile: resolve(process.argv[2]),
  legalComments: 'inline',
})

// Use the pinned Pi catalogs offline. Do not load credentials or refresh providers.
import { OPENAI_MODELS } from '@earendil-works/pi-ai/providers/openai.models'
import { OPENAI_CODEX_MODELS } from '@earendil-works/pi-ai/providers/openai-codex.models'
import { ANTHROPIC_MODELS } from '@earendil-works/pi-ai/providers/anthropic.models'
import { writeFile } from 'node:fs/promises'
const windows = {}
for (const [name, catalog] of Object.entries({
  openai: OPENAI_MODELS,
  codex: OPENAI_CODEX_MODELS,
  claude: ANTHROPIC_MODELS,
})) {
  windows[name] = Object.fromEntries(
    Object.values(catalog).map(({ id, contextWindow }) => [id, contextWindow]),
  )
}
await writeFile(resolve(process.argv[2], '../windows.json'), JSON.stringify(windows))
