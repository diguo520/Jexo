import { defineConfig, fontProviders } from 'astro/config'
import react from '@astrojs/react'

export default defineConfig({
  site: 'https://jexo.molten.sh',
  integrations: [react()],
  // Served from our own domain, so the page makes no request to a font host.
  fonts: [
    { provider: fontProviders.fontsource(), name: 'Funnel Display', cssVariable: '--font-display', weights: ['300 800'], subsets: ['latin'], styles: ['normal'] },
    { provider: fontProviders.fontsource(), name: 'Funnel Sans', cssVariable: '--font-text', weights: ['300 800'], subsets: ['latin'], styles: ['normal'] },
  ],
})
