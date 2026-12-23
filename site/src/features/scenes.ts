import { drawScene, drawTall, SCENE } from '../hero/scene'
import { isDark, onSchemeChange } from '../scheme'

// Each scene is drawn when it is about to be seen, and again when the theme changes.
const seen = new Set<HTMLCanvasElement>()

function draw(canvas: HTMLCanvasElement) {
  const { scene, view } = canvas.dataset
  if (scene === 'valley') {
    const [x, y, w] = view ? view.split(' ').map(Number) : [0, 0, SCENE.w]
    drawScene(canvas, isDark(), false, { x, y, w, h: (w * canvas.height) / canvas.width })
  } else drawTall(canvas, isDark(), scene === 'tall-mist')
}

const near = new IntersectionObserver((entries) => {
  for (const { target, isIntersecting } of entries) {
    if (!isIntersecting) continue
    near.unobserve(target)
    seen.add(target as HTMLCanvasElement)
    draw(target as HTMLCanvasElement)
  }
}, { rootMargin: '800px' })

document.querySelectorAll('canvas[data-scene]').forEach((canvas) => near.observe(canvas))
onSchemeChange(() => seen.forEach(draw))
