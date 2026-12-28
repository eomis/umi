<script setup lang="ts">
import { nextTick, onMounted, onUnmounted, ref, shallowRef } from 'vue'
import { Check } from '@lucide/vue'
import { tr } from '../i18n'
import { clipboardItems, type Item } from './clipboard'
import DateMenu from './DateMenu.vue'

// Keep HTML form binding, labels, validation and change events. Intercept the
// popup itself once for every screen, including nested native modal dialogs.
interface Popup {
  anchor: HTMLElement
  items: Item[]
  kind: 'choice' | 'date' | 'edit' | 'suggestions'
  point?: { x: number; y: number }
}
const menu = shallowRef<Popup>()
const pop = ref<HTMLElement>()
const current = ref(-1)
const failure = ref(false)
const restore = (key: string, el: HTMLElement) => {
  const value = el.getAttribute(key)
  return () => {
    if (value == null) el.removeAttribute(key)
    else el.setAttribute(key, value)
  }
}
let reset: Array<() => void> = []
let noticeTimer: number | undefined
let typed = ''
let lastKey = 0

function close() {
  menu.value = undefined
  for (const action of reset) action()
  reset = []
  typed = ''
  failure.value = false
}
function focusedItem() {
  if (!menu.value) return
  if (menu.value.kind === 'choice' || menu.value.kind === 'suggestions') {
    const el = menu.value.anchor
    if (current.value >= 0)
      el.setAttribute('aria-activedescendant', 'desktop-item-' + current.value)
    else el.removeAttribute('aria-activedescendant')
  }
  void nextTick(() => {
    const box = pop.value
    const option = box?.querySelector<HTMLElement>('[data-current=true]')
    if (!box || !option) return
    if (option.offsetTop < box.scrollTop) box.scrollTop = option.offsetTop - 6
    if (option.offsetTop + option.offsetHeight > box.scrollTop + box.clientHeight)
      box.scrollTop = option.offsetTop + option.offsetHeight - box.clientHeight + 6
  })
}
function position() {
  const el = pop.value
  const info = menu.value
  if (!el || !info) return
  if (!info.anchor.isConnected) {
    close()
    return
  }
  const rect = info.anchor.getBoundingClientRect()
  const x = info.point?.x ?? rect.left
  const bottom = info.point?.y ?? rect.bottom + 5
  const top = info.point?.y ?? rect.top - 5
  const width =
    info.kind === 'choice' || info.kind === 'suggestions' ? Math.min(rect.width, 420) : 0
  el.style.minWidth = Math.max(168, width) + 'px'
  const w = el.offsetWidth
  const h = el.offsetHeight
  const y = bottom + h <= innerHeight - 8 || top < innerHeight - bottom ? bottom : top - h
  el.style.left = Math.max(8, Math.min(x, innerWidth - w - 8)) + 'px'
  el.style.top = Math.max(8, Math.min(y, innerHeight - h - 8)) + 'px'
}
function open(data: Popup) {
  close()
  const { anchor, kind, items } = data
  if (!items.length && kind !== 'date') return
  menu.value = data
  current.value = items.findIndex((row) => row.selected)
  if (current.value < 0 && kind !== 'suggestions' && kind !== 'edit')
    current.value = items.findIndex((row) => !row.disabled)
  if (kind !== 'edit') {
    reset = ['aria-controls', 'aria-expanded', 'aria-activedescendant'].map((k) =>
      restore(k, anchor),
    )
    anchor.setAttribute('aria-expanded', 'true')
    anchor.setAttribute('aria-controls', 'desktop-popup')
  }
  void nextTick(() => {
    const el = pop.value
    if (!el || data !== menu.value) return
    if (el.showPopover && !el.matches(':popover-open')) el.showPopover()
    position()
    focusedItem()
    if (data.kind === 'date') {
      el.querySelector<HTMLElement>('[tabindex="0"], input')?.focus({ preventScroll: true })
    }
  })
}
function commit(field: HTMLInputElement | HTMLSelectElement, value: string) {
  close()
  if (field.disabled || !field.isConnected) return
  field.focus({ preventScroll: true })
  if (field.value === value) return
  field.value = value
  field.dispatchEvent(new Event('input', { bubbles: true }))
  field.dispatchEvent(new Event('change', { bubbles: true }))
}
function choices(anchor: HTMLSelectElement) {
  const items = Array.from(anchor.options)
    .filter((o) => !o.hidden)
    .map((option) => ({
      label: option.label,
      disabled: option.disabled,
      selected: option.selected,
      run: () => commit(anchor, option.value),
    }))
  open({ anchor, kind: 'choice', items })
}
function suggest(anchor: HTMLInputElement, filter: boolean) {
  const list = document.getElementById(anchor.dataset.suggestions ?? '')
  if (!(list instanceof HTMLDataListElement)) return
  const query = filter ? anchor.value.toLowerCase() : ''
  const items = Array.from(list.options)
    .filter((o) => o.value.toLowerCase().includes(query))
    .map((o) => ({
      label: o.value,
      selected: o.value === anchor.value,
      run: () => commit(anchor, o.value),
    }))
  open({ anchor, items, kind: 'suggestions' })
}
function onInput(e: Event) {
  if (e.target instanceof HTMLInputElement && e.target.dataset.suggestions && e.isTrusted)
    suggest(e.target, true)
}
function isSelect(el: EventTarget | null): el is HTMLSelectElement {
  return el instanceof HTMLSelectElement && !el.disabled && !el.multiple && el.size <= 1
}
function isDate(el: EventTarget | null): el is HTMLInputElement {
  return (
    el instanceof HTMLInputElement &&
    !el.disabled &&
    !el.readOnly &&
    ['date', 'time', 'datetime-local'].includes(el.type)
  )
}
function inside(target: EventTarget | null) {
  return target instanceof Node && !!pop.value?.contains(target)
}
function onPointerDown(e: PointerEvent) {
  if (inside(e.target)) return
  if (e.target !== menu.value?.anchor) close()
  if (e.button === 0 && (isSelect(e.target) || isDate(e.target))) {
    e.preventDefault()
    e.target.focus({ preventScroll: true })
  }
}
function onMouseDown(e: MouseEvent) {
  if (isSelect(e.target) || isDate(e.target)) e.preventDefault()
}
function activate(el: HTMLElement) {
  if (menu.value?.anchor === el && menu.value.kind !== 'edit') {
    close()
    return
  }
  el.focus({ preventScroll: true })
  if (isSelect(el)) choices(el)
  else if (isDate(el)) open({ anchor: el, kind: 'date', items: [] })
  else if (el instanceof HTMLInputElement && el.dataset.suggestions) suggest(el, false)
}
function onClick(e: MouseEvent) {
  if (inside(e.target)) return
  const field = e.target
  if (isSelect(field) || isDate(field)) {
    e.preventDefault()
    activate(field)
  } else if (field instanceof HTMLInputElement && field.dataset.suggestions) activate(field)
}
function context(e: MouseEvent) {
  e.preventDefault()
  close()
  if (!(e.target instanceof HTMLElement)) return
  const anchor = e.target
  if (anchor instanceof HTMLInputElement || anchor instanceof HTMLTextAreaElement) anchor.focus()
  const items = clipboardItems(anchor, () => {
    failure.value = true
    window.clearTimeout(noticeTimer)
    noticeTimer = window.setTimeout(() => {
      failure.value = false
    }, 3200)
  })
  open({ anchor, kind: 'edit', items, point: { x: e.clientX, y: e.clientY } })
}
function run(item: Item) {
  if (item.disabled) return
  close()
  item.run()
}
function key(e: KeyboardEvent) {
  if (e.isComposing) return
  const field = e.target
  const info = menu.value
  if (info && e.key === 'Escape') {
    e.preventDefault()
    e.stopPropagation()
    close()
    if (info.kind !== 'edit') info.anchor.focus({ preventScroll: true })
    return
  }
  if (inside(field)) return
  if (e.key === 'Tab') {
    if (info) close()
    return
  }
  if (info && e.key === 'F4') {
    e.preventDefault()
    close()
    return
  }
  if (!info) {
    const start = ['ArrowDown', 'ArrowUp', ' ', 'Enter', 'F4'].includes(e.key)
    const picker =
      isDate(field) && (e.key === ' ' || e.key === 'F4' || (e.altKey && e.key === 'ArrowDown'))
    if (
      (isSelect(field) && start) ||
      picker ||
      (field instanceof HTMLInputElement && field.dataset.suggestions && e.key === 'ArrowDown')
    ) {
      e.preventDefault()
      e.stopPropagation()
      activate(field)
    }
    return
  }
  if (info.kind === 'date') return
  const { items, kind } = info
  const next = e.key === 'ArrowUp' ? -1 : 1
  let index = current.value
  if (e.key === 'Enter' || (e.key === ' ' && kind !== 'suggestions')) {
    const item = items[index]
    if (!item) {
      close()
      if (kind === 'edit') {
        e.preventDefault()
        e.stopPropagation()
      }
      return
    }
    run(item)
  } else if (['Home', 'End', 'ArrowDown', 'ArrowUp'].includes(e.key)) {
    const reverse = e.key === 'End' || next === -1
    if (e.key === 'Home' || e.key === 'End' || index === -1) index = reverse ? items.length : -1
    for (let i = 0; i < items.length; i++) {
      index = (index + (reverse ? -1 : 1) + items.length) % items.length
      if (!items[index]?.disabled) break
    }
    current.value = index
    focusedItem()
  } else if (kind === 'choice' && e.key.length === 1 && !e.metaKey && !e.ctrlKey && !e.altKey) {
    typed = (Date.now() - lastKey < 650 ? typed : '') + e.key.toLowerCase()
    lastKey = Date.now()
    const match = items.findIndex(
      (row) => !row.disabled && row.label.toLowerCase().startsWith(typed),
    )
    if (match >= 0) {
      current.value = match
      focusedItem()
    }
  } else return
  e.preventDefault()
  e.stopPropagation()
}
function outside(e: Event) {
  if (menu.value && !inside(e.target) && menu.value.anchor !== e.target) close()
}
function scroll(e: Event) {
  if (menu.value && !inside(e.target)) close()
}
function bind(attach: boolean) {
  const method = attach ? 'addEventListener' : 'removeEventListener'
  const listen = <T extends keyof DocumentEventMap>(
    type: T,
    handler: (e: DocumentEventMap[T]) => void,
  ) => {
    document[method](type, handler as EventListener, true)
  }
  listen('pointerdown', onPointerDown)
  listen('mousedown', onMouseDown)
  listen('click', onClick)
  listen('input', onInput)
  listen('contextmenu', context)
  listen('keydown', key)
  listen('focusin', outside)
  listen('scroll', scroll)
  listen('close', outside)
  window[method]('resize', close)
  window[method]('blur', close)
}
onMounted(() => bind(true))
onUnmounted(() => {
  bind(false)
  window.clearTimeout(noticeTimer)
  close()
})
</script>

<template>
  <Teleport v-if="menu" :to="menu.anchor.closest('dialog[open]') ?? 'body'">
    <div
      class="desktop-popup"
      ref="pop"
      id="desktop-popup"
      popover="manual"
      :role="menu.kind === 'edit' ? 'menu' : menu.kind === 'date' ? 'dialog' : 'listbox'"
      :aria-label="menu.anchor.getAttribute('aria-label') ?? undefined"
      @pointerdown.stop
    >
      <DateMenu
        v-if="menu.kind === 'date' && isDate(menu.anchor)"
        :field="menu.anchor"
        @choose="commit(menu.anchor, $event)"
      />
      <template v-else>
        <button
          v-for="(item, i) in menu.items"
          :id="'desktop-item-' + i"
          :key="i"
          type="button"
          tabindex="-1"
          :role="menu.kind === 'edit' ? 'menuitem' : 'option'"
          :aria-selected="menu.kind === 'edit' ? undefined : !!item.selected"
          :data-current="i === current"
          :disabled="item.disabled"
          @pointerdown.prevent
          @mousedown.prevent
          @pointermove="current = i"
          @click="run(item)"
        >
          <span>{{ item.label }}</span>
          <kbd v-if="item.shortcut">{{ item.shortcut }}</kbd>
          <Check v-else-if="item.selected" :size="14" />
        </button>
      </template>
    </div>
  </Teleport>
  <div v-if="failure" @click="failure = false" class="clipboard-failure" role="status">
    {{ tr('useEditShortcut') }}
  </div>
</template>
<style scoped>
.desktop-popup {
  position: fixed;
  inset: auto;
  margin: 0;
  padding: 5px;
  color: var(--ink);
  background: var(--sheet);
  border: 1px solid var(--line);
  border-radius: 14px;
  box-shadow:
    0 12px 36px var(--shadow),
    0 2px 8px var(--shadow-soft);
  z-index: 500;
  overflow: auto;
  overscroll-behavior: contain;
  max-width: min(420px, calc(100vw - 16px));
  max-height: min(352px, calc(100vh - 16px));
  scrollbar-width: thin;
}
.desktop-popup > button {
  width: 100%;
  padding: 7px 10px;
  color: var(--ink);
  font-size: 13px;
  line-height: 20px;
  border-radius: 9px;
  justify-content: space-between;
  text-align: left;
}
.desktop-popup > button[data-current='true'] {
  background: var(--soft);
}
.desktop-popup > button > span {
  overflow: hidden;
  white-space: nowrap;
  text-overflow: ellipsis;
}
.desktop-popup > button > kbd {
  font: inherit;
  color: var(--muted);
  font-size: 12px;
}
.desktop-popup > button > svg {
  flex: none;
}
.clipboard-failure {
  position: fixed;
  z-index: 501;
  bottom: 22px;
  left: 50%;
  transform: translateX(-50%);
  font-size: 13px;
  color: var(--sheet);
  background: var(--fill);
  padding: 9px 16px;
  border-radius: 12px;
}
</style>
