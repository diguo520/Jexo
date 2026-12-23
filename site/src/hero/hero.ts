import { isDark, onSchemeChange } from '../scheme'
import { drawMark, type Mark, type Point, type Tool } from './marks'
import { drawScene, HUT, SCENE, SUMMIT, SUN } from './scene'

type Rect = { x: number; y: number; w: number; h: number }
type Drag =
  | { kind: 'select'; from: Point; before: Rect; marks: Mark[] }
  | { kind: 'draw'; mark: Mark }

const hero = document.querySelector<HTMLElement>('.hero')!
const $ = <T extends Element = HTMLElement>(s: string) => hero.querySelector<T>(s)!
const mist = $<HTMLCanvasElement>('.hero-mist')
const clear = $<HTMLCanvasElement>('.hero-clear')
const ink = $<HTMLCanvasElement>('.hero-ink')
const frame = $('.hero-frame')
const size = $('.hero-frame output')
const bar = $('.hero-bar')
const pitch = $('.hero-pitch')
const note = $('.hero-note')
const tools = [...hero.querySelectorAll<HTMLButtonElement>('[data-tool]')]

const NARROW = 1100
const KEYS: Record<string, Tool> = { a: 'arrow', r: 'rect', c: 'counter' }
const font = getComputedStyle(hero).fontFamily

let area: Rect = { x: 0, y: 0, w: 0, h: 0 }
let marks: Mark[] = []
let tool: Tool = 'arrow'
let drag: Drag | null = null
/** The visitor has drawn or selected, so the opening example is gone. */
let touched = false
let playing = 0
let hot = false

const narrow = () => hero.clientWidth <= NARROW

/** Where CSS puts the scene in the hero: object-fit: cover at 62% 100%, below --scene-top. */
function placement() {
  const w = hero.clientWidth, h = hero.clientHeight
  const scale = Math.max(w / SCENE.w, (h - clear.offsetTop) / SCENE.h)
  return { scale, x: (w - SCENE.w * scale) * 0.62, y: h - SCENE.h * scale }
}

function opening(): Rect {
  const w = hero.clientWidth, h = hero.clientHeight
  if (narrow()) {
    const y = Math.round(pitch.getBoundingClientRect().bottom - hero.getBoundingClientRect().top + 56)
    return { x: 22, y, w: w - 44, h: Math.max(180, h - y - 92) }
  }
  const margin = parseFloat(getComputedStyle(pitch.parentElement!).marginLeft) + 24
  const x = Math.round(Math.max(w * 0.455, margin + 510))
  const scene = placement()
  const y = Math.round(Math.max(96, Math.min(h * 0.15, scene.y + SUMMIT.y * scene.scale - 48)))
  // On a very wide page the sun rises past the text column's edge; the frame follows it.
  const right = Math.max(w - margin, scene.x + (SUN.x + SUN.r) * scene.scale + 8)
  return { x, y, w: Math.round(right - x), h: Math.round(h * 0.815 - y) }
}

function example(): Mark[] {
  const { scale, x, y } = placement()
  const hut = { x: x + HUT.x * scale, y: y + HUT.y * scale }
  const text = 'Book this one'
  if (narrow()) {
    const at = { x: area.x + area.w - 172, y: hut.y - 92 }
    return [{ kind: 'text', a: at, text }, { kind: 'arrow', a: { x: at.x + 30, y: at.y + 27 }, b: { x: hut.x + 20 * scale, y: hut.y + 4 * scale } }]
  }
  const at = { x: Math.min(hut.x + 215 * scale, area.x + area.w - 170), y: hut.y - 52 * scale }
  return [{ kind: 'text', a: at, text }, { kind: 'arrow', a: { x: at.x - 12, y: at.y + 4 }, b: { x: hut.x + 18 * scale, y: hut.y + 4 * scale } }]
}

function paint() {
  const w = hero.clientWidth, h = hero.clientHeight, dpr = Math.min(2, devicePixelRatio)
  const { x, y } = area, right = w - x - area.w, bottom = h - y - area.h
  clear.style.clipPath = `inset(${Math.max(0, y - clear.offsetTop)}px ${right}px ${bottom}px ${x}px)`
  frame.style.inset = `${y}px ${right}px ${bottom}px ${x}px`
  size.textContent = `${Math.round(area.w)} × ${Math.round(area.h)}`
  size.toggleAttribute('data-inside', y < 118)
  const half = bar.offsetWidth / 2 + 8
  bar.style.left = `${Math.max(half, Math.min(w - half, x + area.w / 2))}px`
  bar.style.top = `${Math.min(h - 66, y + area.h + 16)}px`

  if (ink.width !== Math.round(w * dpr) || ink.height !== Math.round(h * dpr)) {
    ink.width = Math.round(w * dpr)
    ink.height = Math.round(h * dpr)
  }
  const c = ink.getContext('2d')!
  c.setTransform(dpr, 0, 0, dpr, 0, 0)
  c.clearRect(0, 0, w, h)
  c.beginPath()
  c.save()
  c.rect(x, y, area.w, area.h)
  c.clip()
  marks.forEach((m) => drawMark(c, m, font))
  c.restore()
}

/** The capture on the hero is the screenshot in every demo further down. */
let shared = ''
let shares = 0
async function share() {
  const turn = ++shares
  const blob = await image()
  if (turn !== shares) return
  const previous = shared
  shared = URL.createObjectURL(blob)
  document.querySelectorAll<HTMLImageElement>('img[data-shot]').forEach((img) => (img.src = shared))
  if (previous) URL.revokeObjectURL(previous)
}

function settle() {
  hero.removeAttribute('data-busy')
  paint()
  share()
}

function open() {
  cancelAnimationFrame(playing)
  const to = opening()
  area = to
  marks = example()
  touched = false
  if (matchMedia('(prefers-reduced-motion: reduce)').matches) return settle()

  hero.setAttribute('data-busy', '')
  const [label, arrow] = marks as [Mark, Extract<Mark, { kind: 'arrow' }>]
  const start = performance.now() + 250
  const ease = (t: number) => (t < 0.5 ? 4 * t ** 3 : 1 - (-2 * t + 2) ** 3 / 2)
  const part = (now: number, from: number, length: number) => Math.max(0, Math.min(1, (now - start - from) / length))
  const step = (now: number) => {
    const grown = ease(part(now, 0, 900)), drawn = part(now, 1100, 400)
    area = { ...to, w: Math.max(40, to.w * grown), h: Math.max(30, to.h * grown) }
    marks = now - start < 1000 ? [] : [label, { ...arrow, drawn: ease(drawn) }]
    if (drawn === 1) return settle()
    paint()
    playing = requestAnimationFrame(step)
  }
  playing = requestAnimationFrame(step)
}

/** A press during the opening jumps to its end instead of leaving it half done. */
function skipOpening() {
  if (!hero.hasAttribute('data-busy') || drag) return
  cancelAnimationFrame(playing)
  area = opening()
  marks = example()
  settle()
}

function image() {
  const { scale, x, y } = placement()
  const out = document.createElement('canvas'), density = 2
  out.width = Math.round(area.w * density)
  out.height = Math.round(area.h * density)
  const c = out.getContext('2d')!
  c.scale(density, density)
  c.translate(-area.x, -area.y)
  // Above the scene there is only sky, on a phone.
  c.fillStyle = getComputedStyle(hero).backgroundColor
  c.fillRect(area.x, area.y, area.w, area.h)
  c.drawImage(clear, x, y, SCENE.w * scale, SCENE.h * scale)
  marks.forEach((m) => drawMark(c, m, font))
  return new Promise<Blob>((resolve, reject) => out.toBlob((b) => (b ? resolve(b) : reject(new Error('No image')))))
}

let noteTimer = 0
function say(text: string) {
  note.textContent = text
  note.toggleAttribute('data-show', true)
  clearTimeout(noteTimer)
  noteTimer = window.setTimeout(() => note.removeAttribute('data-show'), 2000)
}

async function copy() {
  try {
    // Safari only allows the write when the pending blob is handed over inside the gesture.
    await navigator.clipboard.write([new ClipboardItem({ 'image/png': image() })])
    say('Copied. Paste it anywhere.')
  } catch {
    say('Your browser blocked the clipboard.')
  }
}

function undo() {
  marks = marks.slice(0, -1)
  touched = true
  settle()
}

function pick(next: Tool) {
  tool = next
  tools.forEach((b) => b.setAttribute('aria-pressed', String(b.dataset.tool === tool)))
}

const at = (e: PointerEvent): Point => {
  const box = hero.getBoundingClientRect()
  return { x: Math.max(0, Math.min(box.width, e.clientX - box.left)), y: Math.max(0, Math.min(box.height, e.clientY - box.top)) }
}
/** The corner under the pointer, as 0 or 1 on each axis. */
const cornerAt = (p: Point) =>
  [[0, 0], [1, 0], [0, 1], [1, 1]].find(([cx, cy]) => Math.hypot(p.x - area.x - cx * area.w, p.y - area.y - cy * area.h) < 18)
const inArea = (p: Point) => p.x > area.x && p.x < area.x + area.w && p.y > area.y && p.y < area.y + area.h

hero.addEventListener('pointerdown', (e) => {
  if (e.button !== 0 || (e.target as Element).closest('a, button, .hero-bar')) return
  skipOpening()
  const p = at(e), corner = cornerAt(p), before = area
  if (!corner && inArea(p)) {
    if (!touched) marks = []
    touched = true
    const mark: Mark = tool === 'counter' ? { kind: tool, a: p, n: marks.filter((m) => m.kind === 'counter').length + 1 } : { kind: tool, a: p, b: p }
    marks = [...marks, mark]
    drag = { kind: 'draw', mark }
  } else if (corner) {
    drag = { kind: 'select', from: { x: area.x + (1 - corner[0]) * area.w, y: area.y + (1 - corner[1]) * area.h }, before, marks }
  } else {
    // A swipe outside the frame scrolls the page.
    if (e.pointerType === 'touch') return
    drag = { kind: 'select', from: p, before, marks }
    marks = []
    area = { ...p, w: 0, h: 0 }
  }
  if (drag.kind === 'select') hero.setAttribute('data-busy', '')
  hero.setPointerCapture(e.pointerId)
  paint()
})

hero.addEventListener('pointermove', (e) => {
  hot = true
  const p = at(e)
  if (!drag) {
    const corner = cornerAt(p)
    hero.style.cursor = corner ? (corner[0] === corner[1] ? 'nwse-resize' : 'nesw-resize') : ''
    return
  }
  if (drag.kind === 'select') {
    const { from } = drag
    area = { x: Math.min(p.x, from.x), y: Math.min(p.y, from.y), w: Math.abs(p.x - from.x), h: Math.abs(p.y - from.y) }
  } else if ('b' in drag.mark) drag.mark.b = p
  else drag.mark.a = p
  paint()
})

function release(cancelled: boolean) {
  if (!drag) return
  const done = drag
  drag = null
  if (done.kind === 'select') {
    if (cancelled || area.w < 60 || area.h < 50) {
      area = done.before
      marks = done.marks
    } else touched = true
  } else if (cancelled || ('b' in done.mark && Math.hypot(done.mark.a.x - done.mark.b.x, done.mark.a.y - done.mark.b.y) < 8)) {
    marks = marks.filter((m) => m !== done.mark)
  }
  settle()
}
hero.addEventListener('pointerup', () => release(false))
hero.addEventListener('pointercancel', () => release(true))
hero.addEventListener('pointerleave', () => (hot = false))

tools.forEach((b) => b.addEventListener('click', () => pick(b.dataset.tool as Tool)))
$('[data-undo]').addEventListener('click', undo)
$('[data-copy]').addEventListener('click', copy)

// Jexo's keys, while the pointer is over the hero.
window.addEventListener('keydown', (e) => {
  if (!hot || drag || hero.hasAttribute('data-busy')) return
  const key = e.key.toLowerCase(), command = e.metaKey || e.ctrlKey
  if (key === 'escape' || (command && key === 'c')) copy()
  else if (command && !e.shiftKey && key === 'z') undo()
  else if (!command && !e.altKey && KEYS[key]) pick(KEYS[key])
  else return
  e.preventDefault()
})

function draw() {
  drawScene(mist, isDark(), true)
  drawScene(clear, isDark(), false)
}
draw()
onSchemeChange(() => {
  draw()
  if (!hero.hasAttribute('data-busy')) share()
})
document.fonts.load(`600 20px ${font}`).catch(() => {}).then(open)

let width = hero.clientWidth
new ResizeObserver(() => {
  if (hero.clientWidth === width) return
  width = hero.clientWidth
  cancelAnimationFrame(playing)
  area = opening()
  marks = example()
  touched = false
  settle()
}).observe(hero)
