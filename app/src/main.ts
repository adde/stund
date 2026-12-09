import { mount } from 'svelte'
import './app.css'
import App from './App.svelte'
import { initApi } from './lib/api'

async function main(): Promise<void> {
  const target = document.getElementById('app')
  if (!target) throw new Error('The page has no #app element.')

  // Development only: `?theme=dark` forces an appearance, `?gallery` shows
  // the component gallery instead of the app.
  if (import.meta.env.DEV) {
    const params = new URLSearchParams(window.location.search)
    const theme = params.get('theme')
    if (theme === 'light' || theme === 'dark') document.documentElement.dataset.theme = theme
    if (params.has('gallery')) {
      const { default: Gallery } = await import('./lib/views/Gallery.svelte')
      mount(Gallery, { target })
      return
    }
  }

  await initApi()
  mount(App, { target })
}

void main()
