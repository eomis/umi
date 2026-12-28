import { createApp } from 'vue'
import './ui/tokens.css'
import './ui/base.css'
import './app.css'
import './ui/desktop.css'
import './ui/settings.css'
import './ui/umi.css'
import { isTauri } from '@tauri-apps/api/core'
import App from './App.vue'
import { example } from './prefs'
import { tr } from './i18n'
import { desktop } from './native'
import { recover } from './backup'

async function start() {
  if (isTauri() && !example) {
    try {
      if (await recover(desktop.backups)) {
        // Recreate all preference refs from the recovered WebView state.
        location.reload()
        return
      }
    } catch {
      const retry = document.createElement('button')
      retry.className = 'btn'
      retry.textContent = tr('backupRecovery') + ' ' + tr('retry')
      retry.onclick = () => location.reload()
      document.querySelector('#app')?.append(retry)
      return
    }
  }
  createApp(App).mount('#app')
}
if (/Mac/.test(navigator.platform) && '__TAURI_INTERNALS__' in window)
  document.documentElement.classList.add('mac-desktop')
if (import.meta.env.DEV && location.pathname === '/ui') {
  import('./ui/Gallery.vue')
    .then(({ default: gallery }) => createApp(gallery).mount('#app'))
    .catch((error) => console.error('Failed to load the component gallery', error))
} else {
  void start()
}
