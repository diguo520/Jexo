import { random } from '../hero/noise'

const SHADES = ['#a79fba', '#d8d2e2', '#7b7196', '#ece8f1', '#c0b8cf', '#938aab']
const rows = [...document.querySelectorAll<HTMLButtonElement>('.booking button')]

function cover(canvas: HTMLCanvasElement, seed: number) {
  const next = random(seed), w = canvas.offsetWidth, h = canvas.offsetHeight, c = canvas.getContext('2d')!
  canvas.width = w * 2
  canvas.height = h * 2
  c.scale(2, 2)
  for (let y = 0; y < h; ) {
    const tall = 7 + next() * 6
    for (let x = 0; x < w; ) {
      const wide = 6 + next() * 10
      c.fillStyle = SHADES[Math.floor(next() * SHADES.length)]
      c.fillRect(x, y, wide + 1, tall + 1)
      x += wide
    }
    y += tall
  }
}

const coverAll = () => rows.forEach((row, i) => cover(row.querySelector('canvas')!, i * 13 + 3))
coverAll()
document.fonts.ready.then(coverAll)
rows.forEach((row) => row.addEventListener('click', () => row.setAttribute('aria-pressed', String(row.getAttribute('aria-pressed') !== 'true'))))
