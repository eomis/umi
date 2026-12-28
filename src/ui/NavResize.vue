<script setup lang="ts">
import { ref, onUnmounted } from 'vue'
import { tr } from '../i18n'
import { railDefault } from './panes'
const props = defineProps<{
  side: 'nav' | 'viewer'
  width: number
  minimum: number
  maximum: number
}>()
const emit = defineEmits<{ resize: [width: number] }>()
const drag = ref<{ id: number; start: number; width: number }>()
const direction = () => (props.side === 'viewer' ? -1 : 1)
function update(value: number) {
  emit('resize', Math.round(Math.max(props.minimum, Math.min(props.maximum, value))))
}
function reset() {
  emit('resize', props.side === 'viewer' ? 0 : railDefault)
}
function start(e: PointerEvent) {
  if (!e.isPrimary || e.button !== 0 || drag.value) return
  e.preventDefault()
  const target = e.currentTarget as HTMLElement
  target.setPointerCapture(e.pointerId)
  drag.value = { id: e.pointerId, start: e.clientX, width: props.width }
  document.documentElement.setAttribute('data-pane-drag', '')
  window.addEventListener('blur', stop)
}
function move(e: PointerEvent) {
  if (drag.value?.id === e.pointerId)
    update(drag.value.width + direction() * (e.clientX - drag.value.start))
}
function stop() {
  if (!drag.value) return
  drag.value = undefined
  document.documentElement.removeAttribute('data-pane-drag')
  window.removeEventListener('blur', stop)
}
onUnmounted(stop)
function key(e: KeyboardEvent) {
  const step = (e.shiftKey ? 32 : 8) * direction()
  if (e.key === 'Enter') {
    e.preventDefault()
    reset()
    return
  }
  const next = (
    {
      ArrowLeft: props.width - step,
      ArrowRight: props.width + step,
      Home: props.minimum,
      End: props.maximum,
    } as Record<string, number>
  )[e.key]
  if (next === undefined) return
  e.preventDefault()
  update(next)
}
</script>
<template>
  <div
    class="nav-grip"
    :class="{ resizing: drag }"
    role="separator"
    tabindex="0"
    :aria-controls="side"
    aria-orientation="vertical"
    :aria-label="side === 'nav' ? tr('adjustRail') : tr('adjustViewer')"
    :title="tr('railHint')"
    :aria-valuenow="width"
    :aria-valuemin="minimum"
    :aria-valuemax="maximum"
    @pointerdown="start"
    @pointermove="move"
    @pointercancel="stop"
    @pointerup="stop"
    @lostpointercapture="stop"
    @dblclick.prevent="reset"
    @keydown="key"
  />
</template>
<style scoped>
.nav-grip[aria-controls='viewer'] {
  transform: translateX(-3.5px);
  flex-basis: 10px;
  margin: 0 -5px;
}
.nav-grip {
  position: relative;
  flex: 0 0 8px;
  margin: 0 -4px;
  cursor: col-resize;
  touch-action: none;
  z-index: 4;
  user-select: none;
}
.nav-grip:before {
  content: '';
  position: absolute;
  top: 50%;
  left: 50%;
  height: 36px;
  width: 4px;
  transform: translate(-50%, -50%);
  border-radius: 3px;
  background: transparent;
  transition: background 0.15s;
}
.nav-grip:is(:hover, :focus-visible, .resizing):before {
  background: color-mix(in srgb, var(--ink) 30%, transparent);
}
.nav-grip:focus-visible {
  outline: none;
}
.nav-grip:focus-visible:before {
  background: var(--focus);
}
</style>
