import {
  computePose,
  blendPoses,
  validateAvatar,
  pointerGaze,
  followGaze,
  followStep,
  REST,
} from 'open-bot-avatar'
export { pointerGaze, followGaze, followStep, REST }
export const holds = {
  sleep: 1.25,
  wake: 0.68,
  idle: 0.46,
  listening: 0.68,
  thinking: 0.86,
  reading: 0.9,
  working: 0.66,
  waiting: 0.8,
  done: 0.67,
  blocked: 0.6,
}
export type Motion = keyof typeof holds
const clamp = (n: number) => Math.max(0, Math.min(1, n)),
  mix = (a: number, b: number, t: number) => a + (b - a) * t
function ease(x: number) {
  x = clamp(x)
  return x * x * (3 - 2 * x)
}
function up(t: number, a: number, b: number) {
  return ease((t - a) / (b - a))
}
function pulse(t: number, a: number, b: number, c: number, d: number) {
  return up(t, a, b) - up(t, c, d)
}
const dot = (x: number) => +x.toFixed(3)
const home = {
  L: 0.57,
  R: 0.85,
  width: 1,
  height: 1,
  slant: 0,
  chin: 0,
  cap: 0,
  shift: 0,
  dx: 0,
  dy: 0,
  eyes: 1,
  gap: 1,
}
export function pose(i: Motion, t: number, gaze?: ReturnType<typeof followGaze>, still = false) {
  const face = computePose({
    state: 'idle',
    seed: 127,
    time: t,
    stateAge: t,
    reducedMotion: still,
    gaze: i === 'idle' ? gaze : undefined,
  })
  const a = { ...home, face }
  const wave = Math.sin(t * 2.8)
  const change = (o: Partial<typeof home>) => Object.assign(a, o)
  const look = (x: number, y: number, r = 0, lock = false) => {
    Object.assign(face, {
      gazeX: x,
      gazeY: y,
      roll: r,
      yaw: x * 0.26,
      pitch: -y * 0.16,
    })
    if (lock) face.blink = 0
  }
  if (i === 'sleep' || i === 'wake') {
    const q = i === 'sleep' ? 0 : up(t, 0.09, 0.77),
      r = i === 'sleep' ? 0 : up(t, 0.24, 0.76),
      l = i === 'sleep' ? 0 : up(t, 0.48, 1.02)
    const reach = i === 'sleep' ? 0 : pulse(t, 0.58, 0.89, 1.04, 1.5)
    change({
      L: l * (home.L + reach * 0.27),
      R: r * home.R + (i === 'wake' ? 0.17 * pulse(t, 0.24, 0.7, 0.85, 1.25) : 0),
      height: mix(0.68 + 0.013 * wave, 1, q) + 0.05 * reach,
      width: mix(1.035, 1, q) - 0.04 * reach,
      chin: (1 - q) * 2,
      dy: (1 - q) * 6,
      eyes:
        i === 'sleep'
          ? 0.085
          : 0.085 + 0.915 * up(t, 0.12, 0.34) + 0.13 * pulse(t, 0.24, 0.44, 0.64, 1.09),
    })
    look(0.19 * (1 - l), 0.15 - 0.48 * r + 0.33 * l, 3 * (l - r), true)
  } else if (i === 'idle') {
    const a1 = pulse(t % 7, 1.18, 1.32, 1.36, 1.7),
      b = pulse(t % 7, 1.49, 1.66, 1.76, 2.08)
    change({
      L: home.L + 0.22 * a1 - 0.08 * face.gazeX,
      R: home.R - 0.21 * b + 0.08 * face.gazeX,
      slant: face.gazeX * 2.4,
    })
  } else if (i === 'listening') {
    const b = pulse(t % 2.6, 0.55, 0.72, 0.79, 1.09)
    change({
      L: 0.97 - 0.18 * b,
      R: 1 - 0.15 * pulse(t % 2.6, 0.25, 0.4, 0.46, 0.72),
      width: 0.907,
      height: 1.026,
      cap: 2,
      dy: 3,
      eyes: 1.04,
    })
    look(0.32 * Math.sin(t * 4), 0.85, -2)
  } else if (i === 'thinking') {
    const x = t % 3.8,
      swap = pulse(x, 1.4, 2.02, 2.95, 3.66),
      sight = pulse(x, 1.28, 1.51, 2.87, 3.13)
    change({
      L: 0.04 + 0.9 * swap,
      R: 0.99 - 0.9 * swap,
      width: 0.968,
      height: 1.015,
      slant: 2 - 4 * swap,
      cap: -1,
      dx: 1.3 - 2.6 * swap,
    })
    look(0.85 - 1.68 * sight, -0.9, -7.6 + 15 * swap)
  } else if (i === 'reading') {
    const x = t % 1.45,
      y = t % 2.9,
      step =
        -0.88 +
        0.54 * up(x, 0.08, 0.2) +
        0.62 * up(x, 0.39, 0.55) +
        0.6 * up(x, 0.75, 0.9) -
        1.76 * up(x, 1.12, 1.28)
    change({
      L: 0.3,
      R: 0.41,
      width: 1.065,
      height: 0.86,
      cap: 3,
      chin: 1.4,
      dy: 1,
      eyes: 0.85,
    })
    look(step, 0.29 + 0.47 * pulse(y, 1.08, 1.3, 2.51, 2.75), 2.1 * step)
  } else if (i === 'working') {
    const x = t % 1.7,
      prep = pulse(x, 0.03, 0.24, 0.26, 0.5),
      stride = pulse(x, 0.21, 0.57, 0.82, 1.33),
      catchup = pulse(x, 0.58, 0.86, 0.96, 1.43)
    change({
      L: 0.52 + 0.2 * prep - 0.46 * stride,
      R: 0.33 + 0.05 * prep - 0.29 * catchup,
      slant: 3 + 7 * stride,
      shift: 1 + 3 * stride,
      height: 0.94 - 0.14 * prep - 0.12 * stride + 0.065 * catchup,
      width: 0.965 + 0.066 * prep + 0.088 * stride,
      dx: -5 - 2 * prep + 4 * stride,
      chin: 2 * stride,
      cap: 3 * stride,
      dy: -1.4 * stride,
    })
    look(0.46 + 0.41 * stride, 0.12 + 0.23 * prep, 2.5 * stride)
    face.squintL = face.squintR = 0.13 + 0.18 * stride
  } else if (i === 'waiting') {
    change({
      L: 0.99,
      R: 0.16,
      width: 0.935,
      height: 1.01,
      eyes: 1.135,
      gap: 0.94,
      slant: -1,
      cap: 1,
    })
    look(0.08, -0.23, 11.5)
  } else if (i === 'done') {
    const press = pulse(t, 0.11, 0.28, 0.34, 0.61),
      rise = pulse(t, 0.31, 0.59, 0.68, 1.1),
      happy = pulse(t, 0.18, 0.41, 0.92, 1.27)
    change({
      L: home.L - 0.61 * press + 0.27 * rise,
      R: home.R - 0.78 * press + 0.145 * rise,
      width: 1 + 0.08 * press - 0.035 * rise,
      height: 1 - 0.235 * press + 0.027 * rise,
      dy: press * 3,
      eyes: 1 - 0.44 * press,
      chin: 1.5 * press,
    })
    look(0, 0.64 * press, 0, true)
    face.lift = -3.4 * rise
    face.eyes = { slit: 0, arc: happy }
  } else {
    const no = pulse(t, 0.2, 0.36, 0.37, 0.5) - pulse(t, 0.38, 0.54, 0.56, 0.78)
    change({
      L: 0.165,
      R: 0.24,
      width: 1.055,
      height: 0.82,
      dx: -3.6 * no,
      dy: 3,
      cap: 6,
      chin: 2.6,
      eyes: 0.51,
    })
    look(-0.3 * no, 0.14, -3 - 3 * no, true)
  }
  return a
}
// Interrupted motion always starts at the visible pose, including both ear heights.
export type SoftPose = ReturnType<typeof pose>
export function between(a: SoftPose | undefined, b: SoftPose, t: number) {
  if (!a || t >= 1) return b
  const out = { ...b, face: blendPoses(a.face, b.face, ease(t)) }
  for (const k of Object.keys(home) as (keyof typeof home)[]) {
    const lag = k === 'L' ? 0.18 : k === 'R' ? 0.04 : 0
    out[k] = mix(a[k], b[k], ease((t - lag) / (1 - lag)))
  }
  return out
}
// Six cubic segments. At zero extension the ear tangents follow the domed crown.
function points(p: typeof home) {
  const l = p.L,
    r = p.R,
    left = 27 - 4 * l + p.shift,
    right = 73 + 2 * r + p.shift,
    top = 21 + 9.5 * Math.max(l, r) + p.cap
  const center = 49.3 + 2 * (l - r) + p.shift,
    ly = 29 - 18.5 * l,
    ry = 29 - 20 * r,
    ls = 6 * (1 - ease(l * 2.3)),
    rs = 6 * (1 - ease(r * 2.3)),
    lean = (r - l) * 2.6
  return [
    [8.6, 61],
    [8.6, 48, left - 8.9, ly + ls, left, ly],
    [left + 9, ly - ls, center - 9, top + lean, center, top],
    [center + 9, top - lean, right - 9, ry - rs, right, ry],
    [right + 9, ry + rs, 91.4, 47, 91.4, 60.8],
    [91.4, 79 + p.chin, 76, 89, 50, 89],
    [23, 89, 8.6, 81 + p.chin, 8.6, 61],
  ]
}
function trace(arr: number[][], transform: (x: number, y: number) => number[]) {
  return (
    arr
      .map((s, i) => {
        const row = []
        for (let j = 0; j < s.length; j += 2) row.push(...transform(s[j]!, s[j + 1]!).map(dot))
        return (i ? 'C' : 'M') + row.join(' ')
      })
      .join('') + 'Z'
  )
}
const definition = {
  version: 1,
  id: 'umi-soft',
  name: 'umi',
  body: { path: trace(points(home), (x, y) => [x, y]) },
  eyes: { x: 50.3, y: 54, spacing: 23, scale: 1.1 },
}
const check = validateAvatar(definition)
if (!check.ok) throw Error(check.errors.join(', '))
export const avatar = check.value
// Build the motion into the path, so standalone SVGs can interpolate the same topology.
export function paths(p: SoftPose, compact = false) {
  const f = p.face,
    theta = (f.roll * Math.PI) / 180,
    c = Math.cos(theta),
    s = Math.sin(theta)
  function world(x: number, y: number) {
    const v = (y - 89) * p.height * f.sy + 34,
      u = (x - 50) * p.width * f.sx + (p.slant * (89 - y)) / 75
    return [50 + p.dx + u * c - v * s, 55 + f.lift + u * s + v * c]
  }
  const body = trace(points(p), world)
  const eyes = [-1, 1].map((side) => {
    const far = clamp(f.yaw * side * 2.6),
      arc = f.eyes.arc
    const x =
      avatar.eyes.x + side * avatar.eyes.spacing * 0.5 * p.gap + f.gazeX * 7.6 + (f.yaw + 0.08) * 6
    const y = avatar.eyes.y + p.dy + f.gazeY * 6.6 - f.pitch * 3 - 0.4 * side
    const rx = ((compact ? 6.25 : 5.45) * (1 - 0.1 * far)) / Math.sqrt(p.width)
    const squint = side < 0 ? f.squintL : f.squintR
    const ry = mix(Math.max(1.49, 5.76 * p.eyes * (1 - 0.82 * f.blink) * (1 - squint)), 2.02, arc)
    const bend = arc * 3.7,
      offset = arc * 1.3
    const frame = [
      [0, -ry - bend],
      [rx * 0.56, -ry - bend, rx, -ry * 0.55, rx, offset],
      [rx, ry * 0.55 + offset, rx * 0.55, ry - bend, 0, ry - bend],
      [-rx * 0.55, ry - bend, -rx, ry * 0.55 + offset, -rx, offset],
      [-rx, -ry * 0.55, -rx * 0.56, -ry - bend, 0, -ry - bend],
    ]
    return trace(frame, (u, v) => world(x + u, y + (v + bend * 0.48) / Math.sqrt(p.height)))
  })
  return [body, ...eyes] as const
}
