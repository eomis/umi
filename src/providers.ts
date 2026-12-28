import { tr } from './i18n'
import { type Effort, type Provider, type Tool, type Worker, sourceName } from './domain'
export function matches(a: Provider, b: Provider | null) {
  return (
    a.type === b?.type &&
    a.model === b.model &&
    ('effort' in a ? a.effort : undefined) === ('effort' in b ? b.effort : undefined) &&
    (a.type !== 'openai' || (b.type === 'openai' && a.base === b.base)) &&
    (!('path' in a) || ('path' in b && a.path === b.path))
  )
}
// CLI model and effort are per user of the connection. Never rebind a worker
// to a different executable or service when its saved connection disappears.
export function sameConnection(a: Provider, b: Provider | null) {
  if (!b || a.type !== b.type) return false
  if ('path' in a) return 'path' in b && a.path === b.path
  return a.model === b.model && (a.type !== 'openai' || (b.type === 'openai' && a.base === b.base))
}
export const toolNames = {
  codex: 'Codex CLI',
  claude: 'Claude Code',
  codebuddy: 'CodeBuddy CLI',
  antigravity: 'Antigravity CLI',
} as const
export const effortLabel = (level: Effort) =>
  tr(
    (
      {
        none: 'effNone',
        minimal: 'effMinimal',
        low: 'effLow',
        medium: 'effMedium',
        high: 'effHigh',
        xhigh: 'effXhigh',
        max: 'effMax',
        ultra: 'effUltra',
        persistent: 'effPersistent',
      } as const
    )[level],
  )
export const providerLabel = (p: Provider) => {
  if ('path' in p) return toolNames[p.type]
  if (p.type === 'ollama') return 'Ollama · ' + p.model
  try {
    return new URL(p.base).host + ' · ' + p.model
  } catch {
    return tr('openaiCompatibleAlt') + ' · ' + p.model
  }
}
export function providerSummary(p: Provider | null) {
  if (!p) return sourceName(p)
  return [
    providerLabel(p),
    'path' in p ? p.model : undefined,
    p.type !== 'ollama' && p.effort
      ? tr('reasoningEffort') + ' ' + effortLabel(p.effort)
      : undefined,
  ]
    .filter(Boolean)
    .join(' · ')
}
export function cliProvider(tool: Tool): Provider {
  return {
    type:
      tool.name === 'Antigravity CLI'
        ? 'antigravity'
        : tool.name === 'Claude Code'
          ? 'claude'
          : tool.name === 'CodeBuddy CLI'
            ? 'codebuddy'
            : 'codex',
    path: tool.path,
  }
}
export function availableSources(sources: Provider[], tools: Tool[]) {
  const list = sources.filter((p) => !('path' in p))
  const cli = tools
    .filter((t) => t.supported)
    .map<Provider>(
      (tool) => sources.find((x) => 'path' in x && x.path === tool.path) ?? cliProvider(tool),
    )
  return [...list, ...cli]
}
export function mentionedWorkers(text: string, workers: Worker[], providers: Provider[]) {
  const names = new Set<string>()
  for (const line of text.split(/\r?\n/)) {
    if (line.trimStart().startsWith('>')) continue
    for (const m of line.matchAll(
      /(?:^|[^\p{L}\p{N}_-])@([\p{L}\p{N}_-]+)(?=$|[^\p{L}\p{N}_-])/gu,
    )) {
      if (m[1]) names.add(m[1])
    }
  }
  return workers.filter(
    (w) => w.enabled && names.has(w.name) && providers.some((p) => sameConnection(p, w.provider)),
  )
}
