import { noise, random, skyline } from './noise'

export const SCENE = { w: 1600, h: 1000 }
/** Where the first arrow points. */
export const HUT = { x: 905, y: 772 }
export const SUMMIT = { x: 985, y: 232 }
export const SUN = { x: 1235, y: 330, r: 66 }

/** The part of the scene a canvas shows, at the canvas's own aspect ratio. */
export type View = { x: number; y: number; w: number; h: number }

type Point = [number, number]
type Ctx = CanvasRenderingContext2D
type Outline = (x: number) => number

const DAY = {
  sky: ['#6a53a4', '#b9709f', '#fb956c', '#ffce94'],
  sun: '#fff0c4', glow: 0.55, stars: false, cloud: 0.42,
  far: '#c07a9f', far2: '#9a68a3', peak: '#6f529b', lit: '#a673a8', snow: '#ffd9c6', snowShade: '#b492c6',
  mid: '#54408a', shore: '#3d2e70', lake: ['#f79a78', '#8a5f9f'], glint: '#ffe3b4', near: '#33265f', front: '#21173f',
  window: '#ffd873', mist: '#ded5e6', mistSky: ['#cdc2dc', '#ddcfe0', '#f3cfc0', '#efd9d3'],
}
const NIGHT: typeof DAY = {
  sky: ['#120c2e', '#2a1d56', '#59397f', '#a0607f'],
  sun: '#fdf3dc', glow: 0.26, stars: true, cloud: 0.14,
  far: '#4f3a78', far2: '#40306a', peak: '#2d2156', lit: '#54407f', snow: '#c8b8e6', snowShade: '#6c5b9c',
  mid: '#241a48', shore: '#1a123a', lake: ['#6b4680', '#221846'], glint: '#e8d8f4', near: '#150e30', front: '#0d0920',
  window: '#ffcf5e', mist: '#241b45', mistSky: ['#191232', '#231a44', '#392a5c', '#3a2b5a'],
}
type Palette = typeof DAY
type Layer = 'far' | 'far2' | 'peak' | 'lit' | 'snow' | 'snowShade' | 'mid' | 'shore' | 'near'
type Paint = (layer: Layer, mist: number) => string

const hex = (n: number) => Math.round(n).toString(16).padStart(2, '0')
const channels = (c: string) => [1, 3, 5].map((i) => parseInt(c.slice(i, i + 2), 16))
const alpha = (c: string, a: number) => c + hex(a * 255)
function mix(a: string, b: string, k: number) {
  const to = channels(b)
  return '#' + channels(a).map((v, i) => hex(v + (to[i] - v) * k)).join('')
}

function vertical(c: Ctx, y0: number, y1: number, colors: string[]) {
  const g = c.createLinearGradient(0, y0, 0, y1)
  colors.forEach((color, i) => g.addColorStop(i / (colors.length - 1), color))
  return g
}

function trace(c: Ctx, points: Point[]) {
  c.beginPath()
  points.forEach((p, i) => (i ? c.lineTo(...p) : c.moveTo(...p)))
  c.closePath()
}
function fill(c: Ctx, points: Point[], color: string) {
  c.fillStyle = color
  trace(c, points)
  c.fill()
}
function dash(c: Ctx, x0: number, x1: number, y: number, width: number, color: string) {
  c.strokeStyle = color
  c.lineWidth = width
  c.beginPath()
  c.moveTo(x0, y)
  c.lineTo(x1, y)
  c.stroke()
}
function disc(c: Ctx, x: number, y: number, r: number, color: string) {
  c.fillStyle = color
  c.beginPath()
  c.arc(x, y, r, 0, Math.PI * 2)
  c.fill()
}

function ridge(c: Ctx, top: Outline, color: string, bottom = SCENE.h) {
  const points: Point[] = [[-9, bottom]]
  for (let x = -9; x <= SCENE.w + 9; x += 3) points.push([x, top(x)])
  points.push([SCENE.w + 9, bottom])
  fill(c, points, color)
}

function pine(c: Ctx, x: number, y: number, size: number, next: () => number) {
  const tiers = 6
  const right: Point[] = [[x, y - size]], left: Point[] = []
  for (let i = 1; i <= tiers; i++) {
    const at = y - size + (size * i) / tiers
    const half = () => ((size * 0.25 * i) / tiers) * (0.8 + next() * 0.4)
    const r = half(), l = half()
    right.push([x + r, at + size * 0.03])
    left.push([x - l, at + size * 0.03])
    if (i < tiers) {
      right.push([x + r * 0.45, at - size * 0.015])
      left.push([x - l * 0.45, at - size * 0.015])
    }
  }
  trace(c, [...right, ...left.reverse()])
  c.fill()
}

type Forest = { step: number; size: [number, number]; seed: number; color: string; from?: number; to?: number; gaps?: number }
function forest(c: Ctx, ground: Outline, { step, size, seed, color, from = 0, to = SCENE.w, gaps = 0 }: Forest) {
  const next = random(seed), density = noise(seed + 5)
  c.fillStyle = color
  for (let x = from; x < to; x += step * (0.45 + next())) {
    if (density(x * 0.012) < gaps) continue
    pine(c, x, ground(x) + 4, size[0] + (size[1] - size[0]) * next() * (0.55 + density(x * 0.02) * 0.6), next)
  }
}

function haze(c: Ctx, y: number, height: number, color: string, strength: number) {
  const g = c.createLinearGradient(0, y - height, 0, y + height)
  g.addColorStop(0, alpha(color, 0))
  g.addColorStop(0.55, alpha(color, strength))
  g.addColorStop(1, alpha(color, 0))
  c.fillStyle = g
  c.fillRect(0, y - height, SCENE.w, height * 2)
}

/** A rough line from the summit down to the base. */
function slope(from: Point, to: Point, seed: number, rough: number) {
  const next = random(seed), steps = 26
  const points: Point[] = [from]
  for (let i = 1; i <= steps; i++) {
    const t = i / steps
    points.push([
      from[0] + (to[0] - from[0]) * t + (next() - 0.5) * rough,
      from[1] + (to[1] - from[1]) * t ** 1.12 + (next() - 0.5) * rough * 0.9,
    ])
  }
  return points
}

type Mountain = { summit: Point; left: number; right: number; base: number; seed: number }
function mountain(c: Ctx, paint: Paint, { summit, left, right, base, seed }: Mountain) {
  const [x, y] = summit
  const l = slope(summit, [left, base], seed, 20)
  const r = slope(summit, [right, base], seed + 1, 20)
  const spine = slope(summit, [x - (right - left) * 0.03, base], seed + 2, 26)
  const up = spine.slice().reverse()
  const body = [...l.slice().reverse(), ...r]
  const next = random(seed + 9)

  fill(c, body, paint('peak', 0.62))
  c.save()
  trace(c, body)
  c.clip()
  fill(c, [...up, ...r], paint('lit', 0.66))
  for (let i = 0; i < 8; i++) {
    const [px, py] = spine[4 + i * 2], n = 70 + next() * 70 + i * 9, t = 0.42 + next() * 0.16
    fill(c, [[px, py], [px + n * t * 1.5, py + n * 0.9], [px + n * t * 2.3, py + n * 1.9], [px + n * t * 0.7, py + n * 1.35], [px - 46, py + n * 0.95]], paint('peak', 0.62))
  }
  for (let i = 0; i < 7; i++) {
    const [px, py] = l[3 + i * 3], n = 80 + next() * 70 + i * 8
    fill(c, [[px, py], [px + n * 0.34, py + n * 0.62], [px + n * 0.22, py + n * 1.7], [px - n * 0.12, py + n * 0.9]], alpha(paint('lit', 0.66), 0.38))
  }

  const snowline: Point[] = []
  for (let sx = left; sx <= right; sx += 15) {
    snowline.push([sx, y + (base - y) * (0.2 + (Math.abs(sx - x) / (right - left)) * 0.5) + (next() - 0.5) * 66])
  }
  trace(c, [[left, y - 40], [right, y - 40], ...snowline.reverse()])
  c.clip()
  fill(c, [[left, y - 40], [x, y - 40], ...spine, [left, base]], paint('snowShade', 0.6))
  fill(c, [...up, [x, y - 40], [right, y - 40], [right, base]], paint('snow', 0.5))
  for (let i = 0; i < 5; i++) {
    const [px, py] = spine[1 + i], w = 18 + next() * 34
    fill(c, [[px, py], [px + w, py + 40 + next() * 40], [px + w * 0.4, py + 90]], paint('snowShade', 0.6))
  }
  c.restore()
  return body
}

function hut(c: Ctx, p: Palette, x: number, y: number) {
  c.save()
  c.translate(x, y)
  c.scale(1.12, 1.12)
  const glow = c.createRadialGradient(-8, -14, 2, -8, -14, 62)
  glow.addColorStop(0, alpha(p.window, 0.6))
  glow.addColorStop(1, alpha(p.window, 0))
  c.fillStyle = glow
  c.fillRect(-80, -90, 150, 140)
  c.fillStyle = p.front
  c.fillRect(12, -68, 10, 24)
  c.fillStyle = mix(p.lit, p.shore, 0.45)
  c.fillRect(-32, -32, 64, 32)
  c.fillStyle = mix(p.lit, p.shore, 0.7)
  for (const y of [-25, -17, -9]) c.fillRect(-32, y, 64, 1.6)
  fill(c, [[-42, -29], [-26, -58], [26, -58], [42, -29]], p.front)
  fill(c, [[-26, -58], [26, -58], [28.5, -53], [-28.5, -53]], p.snow)
  c.fillStyle = p.window
  c.fillRect(-23, -23, 24, 15)
  c.fillRect(11, -23, 12, 23)
  c.fillStyle = p.front
  c.fillRect(-12, -23, 2, 15)
  c.fillRect(-23, -16, 24, 1.8)
  c.restore()
}

/** The hut's light on the water, its trees and its smoke. */
function hutYard(c: Ctx, p: Palette) {
  for (const [x0, x1, y] of [[850, 884, 834], [858, 874, 843], [848, 880, 852]]) dash(c, x0, x1, y, 3, alpha(p.window, 0.6))
  c.fillStyle = p.shore
  pine(c, 926, 812, 54, random(2))
  pine(c, 944, 814, 36, random(4))
  c.strokeStyle = alpha(p.snow, 0.5)
  c.lineWidth = 5
  c.beginPath()
  c.moveTo(891, 726)
  c.bezierCurveTo(880, 703, 906, 690, 895, 664)
  c.bezierCurveTo(889, 650, 900, 640, 904, 622)
  c.stroke()
}

function birds(c: Ctx, color: string) {
  c.strokeStyle = color
  c.lineWidth = 2.4
  for (const [x, y, s] of [[1090, 300, 1], [1118, 286, 0.8], [1062, 284, 0.7], [1140, 306, 0.6]]) {
    c.beginPath()
    c.moveTo(x - 13 * s, y - 5 * s)
    c.quadraticCurveTo(x - 5 * s, y - 8 * s, x, y)
    c.quadraticCurveTo(x + 5 * s, y - 8 * s, x + 13 * s, y - 5 * s)
    c.stroke()
  }
}

/**
 * One valley, drawn twice: clear is what the selection shows, misty is what surrounds it.
 * Both share every outline, so the frame's edges line up.
 */
export function drawScene(canvas: HTMLCanvasElement, dark: boolean, misty: boolean, view: View = { x: 0, y: 0, ...SCENE }) {
  const c = canvas.getContext('2d')!
  const p = dark ? NIGHT : DAY
  const { w, h } = SCENE
  const paint: Paint = (layer, mist) => (misty ? mix(p[layer], p.mist, mist) : p[layer])
  const air = misty ? p.mist : p.sky[3]
  const next = random(7)
  const zoom = canvas.width / view.w
  c.setTransform(zoom, 0, 0, zoom, -view.x * zoom, -view.y * zoom)
  c.lineCap = 'round'

  c.fillStyle = vertical(c, 0, 680, misty ? p.mistSky : p.sky)
  c.fillRect(0, 0, w, h)
  if (p.stars && !misty) for (let i = 0; i < 170; i++) disc(c, next() * w, next() * 430, next() * 1.7 + 0.5, alpha('#ffffff', 0.25 + next() * 0.7))
  const glow = c.createRadialGradient(SUN.x, SUN.y, 50, SUN.x, SUN.y, 520)
  for (const [stop, k] of [[0, 1], [0.35, 0.42], [0.7, 0.1], [1, 0]]) glow.addColorStop(stop, alpha(p.sun, p.glow * k))
  c.fillStyle = glow
  c.fillRect(0, 0, w, h)
  disc(c, SUN.x, SUN.y, SUN.r, misty ? alpha(p.sun, 0.6) : p.sun)
  if (!misty) {
    for (const [x, y, len] of [[1130, 250, 210], [1180, 268, 120], [640, 190, 170], [720, 207, 240], [1330, 420, 190], [880, 150, 120], [250, 240, 260], [330, 258, 120]]) {
      dash(c, x, x + len, y, 9, alpha(p.snow, p.cloud))
    }
  }

  ridge(c, skyline(11, 590, 150, 0.0042), paint('far', 0.82))
  haze(c, 600, 90, air, misty ? 0.7 : 0.4)
  ridge(c, skyline(29, 640, 150, 0.006), paint('far2', 0.76))
  haze(c, 660, 80, air, misty ? 0.7 : 0.32)
  const peak = mountain(c, paint, { summit: [SUMMIT.x, SUMMIT.y], left: 400, right: 1590, base: 735, seed: 41 })
  haze(c, 690, 130, misty ? p.mist : mix(p.sky[2], p.lit, 0.4), misty ? 0.95 : 0.55)
  const mid = skyline(53, 700, 72, 0.009)
  ridge(c, mid, paint('mid', 0.6))
  forest(c, mid, { step: 9, size: [12, 34], seed: 3, color: paint('mid', 0.6) })
  haze(c, 722, 46, misty ? p.mist : p.far, misty ? 0.8 : 0.4)

  c.fillStyle = vertical(c, 730, 900, misty ? p.lake.map((k) => mix(k, p.mist, 0.7)) : p.lake)
  c.fillRect(0, 730, w, h)
  c.save()
  c.beginPath()
  c.rect(0, 730, w, 200)
  c.clip()
  c.globalAlpha = misty ? 0.2 : 0.42
  c.translate(0, 1130)
  c.scale(1, -0.55)
  fill(c, peak, p.peak)
  c.restore()
  if (!misty) {
    const ripple = random(88)
    for (let i = 0; i < 90; i++) {
      const y = 738 + ripple() * 150, k = (y - 730) / 150, half = ((12 + ripple() * 70) * (0.4 + k)) / 2
      const sunlit = i % 3 > 0
      const x = sunlit ? SUN.x + (ripple() - 0.5) * (90 + k * 210) : ripple() * w
      dash(c, x - half, x + half, y, 1.5 + k * 3, sunlit ? alpha(p.glint, 0.75 - k * 0.35) : alpha(p.lake[1], 0.45))
    }
  }
  const shore = paint('shore', 0.5)
  const farShore = skyline(71, 734, 14, 0.02)
  ridge(c, farShore, shore, 744)
  forest(c, farShore, { step: 8, size: [14, 38], seed: 17, color: shore, gaps: 0.3 })

  c.fillStyle = shore
  c.beginPath()
  c.moveTo(-10, 748)
  c.bezierCurveTo(300, 738, 620, 752, 830, 790)
  c.bezierCurveTo(930, 802, 980, 812, 1002, 818)
  c.bezierCurveTo(900, 836, 500, 850, -10, 846)
  c.fill()
  forest(c, (x) => 752 + Math.max(0, x - 420) * 0.075, { step: 15, size: [34, 96], seed: 23, color: shore, to: 800 })
  if (!misty) {
    hut(c, p, 872, 806)
    hutYard(c, p)
    birds(c, p.front)
  }

  const near = skyline(97, 884, 48, 0.006)
  ridge(c, near, paint('near', 0.32))
  forest(c, near, { step: 15, size: [30, 84], seed: 31, color: paint('near', 0.32), gaps: 0.25 })
  if (misty) haze(c, 880, 110, p.mist, 0.55)
  const front = skyline(113, 955, 44, 0.005)
  ridge(c, front, p.front)
  forest(c, front, { step: 24, size: [50, 150], seed: 37, color: p.front, gaps: 0.34 })
}

const TALL = { w: 520, h: 1760, water: 1160 }

function fish(c: Ctx, x: number, y: number, s: number, color: string) {
  c.fillStyle = color
  c.beginPath()
  c.moveTo(x - 34 * s, y)
  c.quadraticCurveTo(x, y - 24 * s, x + 34 * s, y)
  c.quadraticCurveTo(x, y + 24 * s, x - 34 * s, y)
  c.fill()
  fill(c, [[x + 28 * s, y], [x + 52 * s, y - 15 * s], [x + 45 * s, y], [x + 52 * s, y + 15 * s]], color)
  disc(c, x - 20 * s, y - 3 * s, 2.6 * s, DAY.front)
}

/** The page the scrolling capture stitches, from the stars down to the lakebed. */
export function drawTall(canvas: HTMLCanvasElement, dark: boolean, misty: boolean) {
  const c = canvas.getContext('2d')!
  const p = dark ? NIGHT : DAY
  const { w, h, water } = TALL
  const paint: Paint = (layer) => p[layer]
  const next = random(5)
  c.setTransform(canvas.width / w, 0, 0, canvas.height / h, 0, 0)
  c.lineCap = 'round'

  c.fillStyle = vertical(c, 0, 820, ['#150e35', ...p.sky])
  c.fillRect(0, 0, w, h)
  for (let i = 0; i < 120; i++) {
    const y = next() * next() * 420
    disc(c, next() * w, y, next() * 1.7 + 0.5, alpha('#ffffff', (1 - y / 430) * (0.4 + next() * 0.6)))
  }
  c.save()
  c.beginPath()
  c.rect(0, 0, w, 400)
  c.arc(376, 120, 31, 0, Math.PI * 2)
  c.clip('evenodd')
  disc(c, 392, 128, 34, '#fdf3dc')
  c.restore()
  disc(c, 150, 560, 92, alpha(p.sun, 0.25))
  disc(c, 150, 560, 54, p.sun)
  for (const [x, y, len] of [[40, 470, 150], [90, 489, 90], [330, 420, 130], [380, 439, 190], [250, 640, 90]]) dash(c, x, x + len, y, 10, alpha(p.snow, 0.4))

  ridge(c, skyline(12, 780, 120, 0.01), p.far, h)
  haze(c, 800, 80, p.sky[3], 0.4)
  mountain(c, paint, { summit: [318, 520], left: -40, right: 640, base: 960, seed: 61 })
  haze(c, 920, 110, p.sky[2], 0.5)
  const mid = skyline(5, 960, 60, 0.014)
  ridge(c, mid, p.mid, h)
  forest(c, mid, { step: 9, size: [16, 44], seed: 8, color: p.mid, to: w })
  haze(c, 985, 40, p.far, 0.4)
  const shore = skyline(15, 1040, 50, 0.012)
  ridge(c, shore, p.shore, h)
  forest(c, shore, { step: 13, size: [40, 96], seed: 9, color: p.shore, to: w })
  hut(c, p, 150, 1092)
  const near = skyline(25, 1120, 24, 0.01)
  ridge(c, near, p.near, h)
  forest(c, near, { step: 17, size: [40, 100], seed: 19, color: p.near, from: 200, to: w })

  c.fillStyle = vertical(c, water, h, [p.lake[0], '#8a5f9f', '#3f3478', '#1c1440'])
  c.fillRect(0, water, w, h - water)
  const ripple = random(6)
  for (let i = 0; i < 46; i++) {
    const y = water + 8 + ripple() * ripple() * 190, half = 10 + ripple() * 45, x = ripple() * w
    dash(c, x - half, x + half, y, 3, alpha(p.glint, 0.7 - (y - water) / 320))
  }
  for (const [x, width] of [[60, 70], [210, 40], [330, 90]]) {
    const ray = c.createLinearGradient(0, water, 0, 1640)
    ray.addColorStop(0, alpha(p.glint, 0))
    ray.addColorStop(0.2, alpha(p.glint, 0.18))
    ray.addColorStop(1, alpha(p.glint, 0))
    c.fillStyle = ray
    trace(c, [[x, water], [x + width, water], [x + width * 2 + 50, 1640], [x + 40, 1640]])
    c.fill()
  }
  fish(c, 330, 1450, 1.1, '#fb956c')
  fish(c, 230, 1500, 0.7, '#ffce94')
  fish(c, 400, 1525, 0.6, '#ffce94')
  fish(c, 130, 1420, 0.5, '#e58aa0')
  ridge(c, skyline(33, 1690, 60, 0.012), '#150e33', h)
  c.lineWidth = 7
  for (let i = 0; i < 16; i++) {
    const x = 20 + i * 33 + ripple() * 14, len = 50 + ripple() * 120
    c.strokeStyle = i % 2 ? '#2f2560' : '#46377f'
    c.beginPath()
    c.moveTo(x, 1740)
    c.bezierCurveTo(x - 20, 1740 - len * 0.4, x + 22, 1740 - len * 0.6, x + 4, 1740 - len)
    c.stroke()
  }
  if (misty) {
    c.fillStyle = alpha(p.mist, 0.74)
    c.fillRect(0, 0, w, h)
  }
}
