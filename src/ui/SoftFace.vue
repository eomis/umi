<script setup lang="ts">
import { computed, ref, watch, onMounted, onBeforeUnmount } from 'vue'
import {
  pose,
  paths,
  between,
  holds,
  followStep,
  pointerGaze,
  followGaze,
  REST,
  type Motion,
  type SoftPose,
} from './soft'
const props = defineProps<{ motion: Motion; size: number; alt: string; interactive?: boolean }>()
const root = ref<SVGSVGElement>()
const reduce = window.matchMedia('(prefers-reduced-motion: reduce)')
const resting = ref<Motion>('idle')
const state = computed(() =>
  props.interactive && props.motion === 'idle' ? resting.value : props.motion,
)
let current: SoftPose = pose(state.value, holds[state.value], undefined, true)
let origin: SoftPose | undefined
let gaze = REST,
  target: ReturnType<typeof pointerGaze> | null = null
let frame = 0,
  last = 0,
  start = 0,
  timer = 0
function render(now: number) {
  const svg = root.value
  if (!svg || document.hidden) return
  const motion = state.value,
    still = reduce.matches
  const elapsed = still ? holds[motion] : (now - start) / 1000
  const limit = motion === 'idle' || motion === 'sleep' || motion === 'waiting' ? 50 : 30
  if (!last || still || now - last >= limit) {
    gaze = followStep(gaze, motion === 'idle' ? target : null, (now - last) / 1000, still).state
    const next = pose(motion, elapsed, still ? undefined : followGaze(gaze), still)
    current = still ? next : between(origin, next, elapsed / (motion === 'done' ? 0.21 : 0.41))
    paths(current, props.size <= 24).forEach((d, i) => svg.children[i]?.setAttribute('d', d))
    last = now
  }
  if (!still && !(motion === 'blocked' && elapsed > 1.2)) frame = requestAnimationFrame(render)
}
function restart() {
  cancelAnimationFrame(frame)
  origin = current
  last = 0
  start = performance.now()
  render(start)
}
function settle() {
  clearTimeout(timer)
  resting.value = 'idle'
  if (props.interactive && props.motion === 'idle')
    timer = window.setTimeout(() => {
      resting.value = 'sleep'
    }, 90000)
}
function wake() {
  if (props.motion !== 'idle') return
  if (resting.value === 'wake') return
  if (resting.value === 'sleep') {
    clearTimeout(timer)
    resting.value = 'wake'
    timer = window.setTimeout(settle, 1300)
  } else settle()
}
function move(e: PointerEvent) {
  if (!root.value || props.motion !== 'idle' || reduce.matches) return
  const box = root.value.getBoundingClientRect()
  target =
    Math.hypot(e.clientX - box.left - box.width / 2, e.clientY - box.top - box.height / 2) < 195
      ? pointerGaze(e, box)
      : null
  wake()
}
function leave() {
  target = null
}
function tap() {
  if (!props.interactive || props.motion !== 'idle' || reduce.matches) return
  clearTimeout(timer)
  resting.value = 'sleep'
  timer = window.setTimeout(wake, 520)
}
function visibility() {
  if (document.hidden) {
    cancelAnimationFrame(frame)
    leave()
    if (props.interactive) resting.value = 'sleep'
  } else {
    if (props.interactive) wake()
    restart()
  }
}
watch(state, restart, { flush: 'post' })
watch(
  () => props.motion,
  () => {
    leave()
    settle()
  },
)
onMounted(() => {
  reduce.addEventListener('change', restart)
  document.addEventListener('visibilitychange', visibility)
  if (props.interactive) {
    document.addEventListener('pointermove', move)
    document.addEventListener('pointerleave', leave)
    window.addEventListener('keydown', wake)
    window.addEventListener('focus', wake)
    settle()
  }
  restart()
})
onBeforeUnmount(() => {
  clearTimeout(timer)
  cancelAnimationFrame(frame)
  reduce.removeEventListener('change', restart)
  document.removeEventListener('visibilitychange', visibility)
  document.removeEventListener('pointermove', move)
  document.removeEventListener('pointerleave', leave)
  window.removeEventListener('keydown', wake)
  window.removeEventListener('focus', wake)
})
</script>
<template>
  <svg
    ref="root"
    class="umi-mark umi-soft"
    :data-motion="state"
    :width="size"
    :height="size"
    viewBox="0 0 100 100"
    :role="alt ? 'img' : undefined"
    :aria-label="alt || undefined"
    :aria-hidden="!alt"
    @click="tap"
  >
    <path fill="#19191a" />
    <path fill="#fffefb" />
    <path fill="#fffefb" />
  </svg>
</template>
