export type Point = { x: number; y: number }
export type Tool = 'arrow' | 'rect' | 'counter'
export type Mark =
  | { kind: 'arrow'; a: Point; b: Point; drawn?: number }
  | { kind: 'rect'; a: Point; b: Point }
  | { kind: 'counter'; a: Point; n: number }
  | { kind: 'text'; a: Point; text: string }

const RED = '#ff3b30'

function arrow(c: CanvasRenderingContext2D, a: Point, b: Point, drawn: number) {
  const dx = b.x - a.x, dy = b.y - a.y
  const bend = { x: (a.x + b.x) / 2 - dy * 0.12, y: (a.y + b.y) / 2 + dx * 0.12 }
  const steps = 30
  let tip = a, before = a
  c.beginPath()
  c.moveTo(a.x, a.y)
  for (let i = 1; i <= steps * drawn; i++) {
    const t = i / steps, u = 1 - t
    before = tip
    tip = { x: u * u * a.x + 2 * t * u * bend.x + t * t * b.x, y: u * u * a.y + 2 * t * u * bend.y + t * t * b.y }
    c.lineTo(tip.x, tip.y)
  }
  c.stroke()
  if (tip === a) return
  const angle = Math.atan2(tip.y - before.y, tip.x - before.x), head = Math.min(22, Math.hypot(dx, dy) * 0.4)
  c.beginPath()
  c.moveTo(tip.x - head * Math.cos(angle - 0.55), tip.y - head * Math.sin(angle - 0.55))
  c.lineTo(tip.x, tip.y)
  c.lineTo(tip.x - head * Math.cos(angle + 0.55), tip.y - head * Math.sin(angle + 0.55))
  c.stroke()
}

export function drawMark(c: CanvasRenderingContext2D, mark: Mark, font: string) {
  const { a } = mark
  c.save()
  c.strokeStyle = c.fillStyle = RED
  c.lineWidth = 5
  c.lineCap = c.lineJoin = 'round'
  c.textBaseline = 'middle'
  if (mark.kind === 'arrow') arrow(c, a, mark.b, mark.drawn ?? 1)
  if (mark.kind === 'rect') {
    c.beginPath()
    c.roundRect(Math.min(a.x, mark.b.x), Math.min(a.y, mark.b.y), Math.abs(mark.b.x - a.x), Math.abs(mark.b.y - a.y), 7)
    c.stroke()
  }
  if (mark.kind === 'counter') {
    c.beginPath()
    c.arc(a.x, a.y, 19, 0, Math.PI * 2)
    c.fill()
    c.fillStyle = '#fff'
    c.font = `600 21px ${font}`
    c.textAlign = 'center'
    c.fillText(String(mark.n), a.x, a.y + 1)
  }
  if (mark.kind === 'text') {
    c.font = `600 20px ${font}`
    c.beginPath()
    c.roundRect(a.x, a.y - 20, c.measureText(mark.text).width + 26, 40, 9)
    c.fill()
    c.fillStyle = '#fff'
    c.fillText(mark.text, a.x + 13, a.y + 1)
  }
  c.restore()
}
