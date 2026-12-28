import { createApp, h, type Component } from 'vue'
import DesktopMenus from './ui/DesktopMenus.vue'
import './ui/tailwind.css'
import './ui/tokens.css'
import './ui/base.css'
import './app.css'
import './ui/desktop.css'
import './ui/settings.css'
import './ui/umi.css'
import './ui/focus.css'
import { isTauri } from '@tauri-apps/api/core'
import App from './App.vue'
import { example } from './prefs'
import { tr } from './i18n'
import { desktop } from './native'
import { recover } from './backup'

// Some WebViews carry keyboard focus visuals into a pointer-opened sheet.
// The first key restores keyboard indicators before native focus moves.
function pointer() {
  document.documentElement.toggleAttribute('data-umi-pointer', true)
}
function keyboard() {
  document.documentElement.removeAttribute('data-umi-pointer')
}
window.addEventListener('pointerdown', pointer, true)
window.addEventListener('keydown', keyboard, true)
if (import.meta.hot)
  import.meta.hot.dispose(() => {
    window.removeEventListener('pointerdown', pointer, true)
    window.removeEventListener('keydown', keyboard, true)
    keyboard()
  })

function mount(view: Component) {
  createApp({ render: () => [h(view), h(DesktopMenus)] }).mount('#app')
}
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
  mount(App)
}
if (/Mac/.test(navigator.platform) && '__TAURI_INTERNALS__' in window)
  document.documentElement.classList.add('mac-desktop')
if (import.meta.env.DEV && location.pathname === '/ui') {
  import('./ui/Gallery.vue')
    .then(({ default: gallery }) => mount(gallery))
    .catch((error) => console.error('Failed to load the component gallery', error))
} else {
  void start()
}
