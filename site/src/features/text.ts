const read = document.querySelector<HTMLElement>('.sign-text')!
const button = read.querySelector('button')!
const label = button.textContent
let timer = 0

button.addEventListener('click', async () => {
  try {
    await navigator.clipboard.writeText(read.querySelector('p')!.innerText)
    button.textContent = 'Copied'
  } catch {
    button.textContent = 'Blocked by the browser'
  }
  clearTimeout(timer)
  timer = window.setTimeout(() => (button.textContent = label), 1600)
})
