const stage = document.querySelector<HTMLElement>('.post-stage')!
const backdrop = stage.querySelector<HTMLElement>('.backdrop')!
const shot = stage.querySelector('img')!
const buttons = [...document.querySelectorAll<HTMLButtonElement>('.ratios button')]
let ratio = 16 / 9

function fit() {
  const height = Math.min(stage.clientHeight, stage.clientWidth / ratio), width = height * ratio
  backdrop.style.width = `${width}px`
  backdrop.style.height = `${height}px`
  if (!shot.naturalWidth) return
  const shape = shot.naturalWidth / shot.naturalHeight
  const w = Math.min(width * 0.8, height * 0.82 * shape)
  shot.style.width = `${w}px`
  shot.style.height = `${w / shape}px`
}

buttons.forEach((button) =>
  button.addEventListener('click', () => {
    ratio = Number(button.dataset.ratio)
    buttons.forEach((b) => b.setAttribute('aria-pressed', String(b === button)))
    fit()
  }),
)
shot.addEventListener('load', fit)
new ResizeObserver(fit).observe(stage)
