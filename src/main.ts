import { createApp } from 'vue'
import './ui/tokens.css'
import './ui/base.css'
import './app.css'
import './ui/desktop.css'
import './ui/settings.css'
import './ui/umi.css'
import App from './App.vue'
if (/Mac/.test(navigator.platform) && '__TAURI_INTERNALS__' in window)
  document.documentElement.classList.add('mac-desktop')
if (import.meta.env.DEV && location.pathname === '/ui') {
  import('./ui/Gallery.vue')
    .then(({ default: gallery }) => createApp(gallery).mount('#app'))
    .catch((error) => console.error('Failed to load the component gallery', error))
} else {
  createApp(App).mount('#app')
}
