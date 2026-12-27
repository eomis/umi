import { type Provider, type Tool, type Worker, sourceName } from './domain'
export function matches(a: Provider, b: Provider | null) {
  return (
    a.type === b?.type &&
    a.model === b.model &&
    (a.type !== 'openai' || (b.type === 'openai' && a.base === b.base)) &&
    (!('path' in a) || ('path' in b && a.path === b.path))
  )
}
export const providerLabel = (p: Provider) =>
  ['path' in p ? p.path : p.type === 'openai' ? p.base : 'Ollama', sourceName(p)].join(' · ')
export function cliProvider(tool: Tool): Provider {
  return {
    type:
      tool.name === 'Claude Code'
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
    (w) => w.enabled && names.has(w.name) && providers.some((p) => matches(p, w.provider)),
  )
}
