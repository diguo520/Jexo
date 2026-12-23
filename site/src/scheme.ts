// The page's color scheme: the system's, unless the footer switch set data-theme on <html>.
const media = () => window.matchMedia('(prefers-color-scheme: dark)')

export function onSchemeChange(change: () => void) {
  const m = media()
  m.addEventListener('change', change)
  const observer = new MutationObserver(change)
  observer.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme'] })
  return () => {
    m.removeEventListener('change', change)
    observer.disconnect()
  }
}

export const isDark = () => {
  const set = document.documentElement.dataset.theme
  return set ? set === 'dark' : media().matches
}
