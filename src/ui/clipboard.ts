import { tr } from '../i18n'

export interface Item {
  label: string
  shortcut?: string
  disabled?: boolean
  selected?: boolean
  run: () => void
}

type Editor = HTMLInputElement | HTMLTextAreaElement
function isEditor(el: HTMLElement): el is Editor {
  return (
    el instanceof HTMLTextAreaElement ||
    (el instanceof HTMLInputElement &&
      ['text', 'search', 'password', 'url', 'email', 'tel'].includes(el.type))
  )
}
const modifier = /Mac/.test(navigator.platform) ? '⌘' : 'Ctrl+'

// Read clipboard contents only on an explicit Paste action. Keep editing shortcuts
// native and preserve undo history in WebViews that support insertText.
export function clipboardItems(el: HTMLElement, onFailure: () => void): Item[] {
  const field = isEditor(el) ? el : undefined
  const writable = field && !field.disabled && !field.readOnly
  const selected = field
    ? field.value.slice(field.selectionStart ?? 0, field.selectionEnd ?? 0)
    : window.getSelection()?.toString()
  const canCopy = !!selected && field?.type !== 'password'
  if (!field && !selected) return []
  const items: Item[] = []
  if (writable && canCopy)
    items.push({
      label: tr('cutText'),
      shortcut: modifier + 'X',
      run: () => {
        if (!document.execCommand('cut')) onFailure()
      },
    })
  if (canCopy)
    items.push({
      label: tr('copy'),
      shortcut: modifier + 'C',
      run: () => {
        if (!navigator.clipboard) return onFailure()
        if (!document.execCommand('copy'))
          void navigator.clipboard.writeText(selected!).catch(onFailure)
      },
    })
  if (writable)
    items.push({
      label: tr('pasteText'),
      shortcut: modifier + 'V',
      run: () => {
        if (!navigator.clipboard) return onFailure()
        void navigator.clipboard
          .readText()
          .then((text) => {
            if (!text || document.activeElement !== field || field.readOnly || field.disabled)
              return
            if (!document.execCommand('insertText', false, text)) onFailure()
          })
          .catch(onFailure)
      },
    })
  if (field && field.value)
    items.push({ label: tr('selectAllText'), shortcut: modifier + 'A', run: () => field.select() })
  return items
}
