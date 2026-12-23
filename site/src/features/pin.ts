const desk = document.querySelector<HTMLElement>('.desk')!
const pin = desk.querySelector<HTMLElement>('.pin')!
const opacity = desk.querySelector<HTMLInputElement>('input')!

let grab: { x: number; y: number } | null = null
pin.addEventListener('pointerdown', (e) => {
  pin.setPointerCapture(e.pointerId)
  grab = { x: e.clientX - pin.offsetLeft, y: e.clientY - pin.offsetTop }
})
pin.addEventListener('pointermove', (e) => {
  if (!grab) return
  pin.style.right = 'auto'
  pin.style.left = `${Math.max(-40, Math.min(desk.clientWidth - 80, e.clientX - grab.x))}px`
  pin.style.top = `${Math.max(-20, Math.min(desk.clientHeight - 80, e.clientY - grab.y))}px`
})
for (const end of ['pointerup', 'pointercancel'] as const) pin.addEventListener(end, () => (grab = null))
opacity.addEventListener('input', () => (pin.style.opacity = String(Number(opacity.value) / 100)))
