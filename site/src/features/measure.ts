const board = document.querySelector<HTMLElement>('.measure')!
const lines = board.querySelector('svg')!
const color = board.querySelector<HTMLElement>('.measure-color')!
const parts = [...board.querySelectorAll<HTMLElement>('[data-color]')]

const tag = (x: number, y: number, value: number) => {
  const text = String(Math.round(value)), w = text.length * 9 + 16
  return `<rect x="${x - w / 2}" y="${y - 13}" width="${w}" height="26" rx="7"/><text x="${x}" y="${y + 5}">${text}</text>`
}

/** Runs a line each way from the pointer to the nearest edge, as the ruler does. */
function measure(x: number, y: number, heightTag?: number) {
  const origin = board.getBoundingClientRect()
  let left = 0, right = origin.width, top = 0, bottom = origin.height
  let under = board.dataset.background!
  for (const part of parts) {
    const box = part.getBoundingClientRect()
    const l = box.left - origin.left, r = box.right - origin.left, t = box.top - origin.top, b = box.bottom - origin.top
    const inColumn = x >= l && x <= r, inRow = y >= t && y <= b
    if (inRow) for (const edge of [l, r]) edge <= x ? (left = Math.max(left, edge)) : (right = Math.min(right, edge))
    if (inColumn) for (const edge of [t, b]) edge <= y ? (top = Math.max(top, edge)) : (bottom = Math.min(bottom, edge))
    if (inColumn && inRow) under = part.dataset.color!
  }
  const width = right - left, height = bottom - top
  const middle = (left + right) / 2
  lines.innerHTML =
    `<path d="M${left} ${y}H${right}M${x} ${top}V${bottom}M${left + 1} ${y - 7}v14M${right - 1} ${y - 7}v14M${x - 7} ${top + 1}h14M${x - 7} ${bottom - 1}h14"/>` +
    tag(Math.max(28, Math.min(origin.width - 28, Math.abs(middle - x) < 40 ? middle + 46 : middle)), Math.max(16, y), width) +
    tag(x < 60 ? x + 30 : x - 30, heightTag ?? Math.max(16, height < 90 ? top - 16 : top + height * 0.2), height)
  color.style.setProperty('--picked', under)
  color.lastElementChild!.textContent = under
  color.style.left = `${Math.min(origin.width - 116, x + 14)}px`
  color.style.top = `${Math.max(6, y - 46)}px`
}

/** At rest it measures a clear spot on the card. */
function rest() {
  const origin = board.getBoundingClientRect()
  const [text, price, button] = ['p', '.hut-price', '.hut-button'].map((s) => board.querySelector(s)!.getBoundingClientRect())
  if (origin.width < 420) {
    const y = price.bottom - origin.top + 15
    return measure(button.right - origin.left - 6, y, y + 28)
  }
  measure(button.left - origin.left + button.width * 0.84, (text.bottom + price.top) / 2 - origin.top, (price.bottom + button.top) / 2 - origin.top)
}

board.addEventListener('pointermove', (e) => {
  const origin = board.getBoundingClientRect()
  measure(e.clientX - origin.left, e.clientY - origin.top)
})
board.addEventListener('pointerleave', rest)
new ResizeObserver(rest).observe(board)
document.fonts.ready.then(rest)
