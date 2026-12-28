<script setup lang="ts">
import { computed, h, type VNodeChild } from 'vue'
import { Lexer, type Token, type MarkedToken, type Tokens } from 'marked'
import { pageUrl } from '../viewer'
import CodeBlock from './CodeBlock.vue'
const props = defineProps<{ text: string; open?: (url: string) => void }>()

// Parse, never inject. No HTML interpreter, remote images, arbitrary attributes or URL schemes.
function nodes(tokens: Token[], depth = 0): VNodeChild[] {
  if (depth > 24) return tokens.map((t) => t.raw)
  const next = (children: Token[]) => nodes(children, depth + 1)
  const cells = (row: Tokens.TableCell[]) =>
    h(
      'tr',
      row.map((c) =>
        h(c.header ? 'th' : 'td', { style: { textAlign: c.align ?? 'left' } }, next(c.tokens)),
      ),
    )
  return tokens.map((token) => {
    const t = token as MarkedToken
    switch (t.type) {
      case 'space':
      case 'def':
        return null
      case 'text':
        return t.tokens ? next(t.tokens) : t.text
      case 'escape':
        return t.text
      case 'br':
      case 'hr':
        return h(t.type)
      case 'paragraph':
        return h('div', { class: 'prose-line' }, next(t.tokens))
      case 'heading':
        return h('h' + Math.min(6, t.depth + 1), next(t.tokens))
      case 'blockquote':
      case 'strong':
      case 'em':
      case 'del':
        return h(t.type, next(t.tokens))
      case 'codespan':
        return h('code', t.text)
      case 'code':
        return h(CodeBlock, { code: t.text, lang: t.lang?.split(/\s+/)[0] })
      case 'list':
        return h(t.ordered ? 'ol' : 'ul', { start: t.ordered ? t.start : undefined }, next(t.items))
      case 'list_item':
        return h('li', { class: { checkitem: t.task } }, next(t.tokens))
      case 'checkbox':
        return t.checked ? '☑ ' : '☐ '
      case 'table':
        return h('div', { class: 'table-wrap' }, [
          h('table', [h('thead', [cells(t.header)]), h('tbody', t.rows.map(cells))]),
        ])
      case 'link': {
        const url = pageUrl(t.href)
        return url && props.open
          ? h(
              'button',
              { type: 'button', class: 'md-link', title: url, onClick: () => props.open?.(url) },
              next(t.tokens),
            )
          : t.raw
      }
      case 'image':
        return t.text || t.raw
      default:
        return t.raw
    }
  })
}
const tree = computed(() => {
  try {
    return nodes(Lexer.lex(props.text, { gfm: true, breaks: true }))
  } catch {
    return [h('div', { class: 'plain' }, props.text)]
  }
})
const Body = () => h('div', { class: 'umi-prose' }, tree.value)
</script>
<template><Body /></template>
<style>
.umi-prose.paper {
  margin-top: 1.15em;
  font-size: 14.5px;
  line-height: 1.82;
}
.umi-prose {
  min-width: 0;
  max-width: 100%;
  white-space: normal;
  overflow-wrap: anywhere;
  font-size: inherit;
  line-height: 1.72;
  color: var(--ink);
  user-select: text;
}
.umi-prose .plain {
  white-space: pre-wrap;
}
.umi-prose :is(h2, h3, h4, h5, h6) {
  color: var(--ink);
  font-weight: 650;
  line-height: 1.45;
  letter-spacing: -0.015em;
  font-size: 1em;
  margin: 1.25em 0 0.42em;
}
.umi-prose h2 {
  font-size: 1.2em;
}
.umi-prose h3 {
  font-size: 1.08em;
}
.umi-prose :is(ul, ol, blockquote, hr, .table-wrap, .code-block, .prose-line) {
  margin: 0.72em 0;
}
.umi-prose :is(ul, ol) {
  padding-inline-start: 1.55em;
}
.umi-prose li {
  padding-left: 0.12em;
  margin: 0.28em 0;
}
.umi-prose li::marker {
  color: var(--muted);
  font-size: 0.9em;
}
.umi-prose li.checkitem {
  list-style: none;
}
.umi-prose li :is(ul, ol) {
  margin: 0.25em 0;
}
.umi-prose strong {
  font-weight: 650;
}
.umi-prose blockquote {
  padding: 0.25em 0 0.25em 1em;
  border-left: 3px solid var(--line-strong);
  color: var(--secondary);
}
.umi-prose hr {
  border: 0;
  border-top: 1px solid var(--line);
}
.umi-prose code {
  font:
    0.89em/1.6 ui-monospace,
    SFMono-Regular,
    Consolas,
    monospace;
  background: var(--hover);
  border-radius: 5px;
  padding: 0.13em 0.35em;
  box-decoration-break: clone;
  -webkit-box-decoration-break: clone;
}
.umi-prose .md-link {
  display: inline;
  text-align: inherit;
  text-decoration: underline;
  text-underline-offset: 3px;
  text-decoration-color: var(--line-strong);
  user-select: text;
}
.umi-prose .md-link:hover {
  text-decoration-color: currentColor;
}
.umi-prose .table-wrap {
  max-width: 100%;
  overflow: auto;
  border: 1px solid var(--control-line);
  border-radius: 11px;
  scrollbar-width: thin;
  background: var(--sheet);
}
.umi-prose table {
  width: 100%;
  border-collapse: collapse;
  font-size: 0.91em;
  line-height: 1.55;
}
.umi-prose :is(td, th) {
  padding: 8px 11px;
  min-width: 6em;
  vertical-align: top;
}
.umi-prose th {
  background: var(--soft);
  font-weight: 600;
}
.umi-prose td {
  border-top: 1px solid var(--line);
}
.umi-prose > :first-child,
.umi-prose :is(blockquote, li) > :first-child {
  margin-top: 0;
}
.umi-prose > :last-child,
.umi-prose :is(blockquote, li) > :last-child {
  margin-bottom: 0;
}
</style>
