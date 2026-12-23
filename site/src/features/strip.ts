// Scrolling the page is the demo: the frame stays in view and everything above it is captured.
const strip = document.querySelector<HTMLElement>('.strip')!
const captured = strip.querySelector<HTMLCanvasElement>('.strip-clear')!
const frame = strip.querySelector<HTMLElement>('.frame')!
const size = document.querySelector<HTMLElement>('.strip-size')!

let queued = false
function update() {
  queued = false
  const { top, height } = strip.getBoundingClientRect()
  const window = Math.min(300, height * 0.2)
  const end = Math.max(window, Math.min(height, innerHeight * 0.74 - top))
  captured.style.clipPath = `inset(0 0 ${height - end}px)`
  frame.style.height = `${window}px`
  frame.style.transform = `translateY(${end - window}px)`
  size.textContent = `${captured.width} × ${Math.round((end / height) * captured.height)} px`
}
function queue() {
  if (queued) return
  queued = true
  requestAnimationFrame(update)
}
addEventListener('scroll', queue, { passive: true })
addEventListener('resize', queue)
update()
