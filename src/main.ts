import { createApp } from 'vue'
import { createPinia } from 'pinia'
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow'
import App from './App.vue'
import Widget from './widget/Widget.vue'
import TrayMenu from './tray/TrayMenu.vue'
import ReminderPopup from './reminder/ReminderPopup.vue'
import './styles/theme.css'

const isMac = navigator.userAgent.includes('Mac')
if (isMac) {
  document.body.classList.add('is-mac')
}
if (navigator.userAgent.includes('Windows')) {
  document.body.classList.add('is-windows')
}
if (isMac || navigator.userAgent.includes('Windows')) {
  document.addEventListener('contextmenu', (e) => {
    const target = e.target as HTMLElement | null
    if (target?.closest('input, textarea, [contenteditable="true"]')) return
    e.preventDefault()
  })
}

const savedFont = localStorage.getItem('tw-font-size')
document.body.dataset.font =
  savedFont === 'medium' || savedFont === 'large' ? savedFont : 'small'

const label = getCurrentWebviewWindow().label
if (label === 'widget' || label === 'tray-menu' || label === 'reminder') {
  document.body.classList.add('is-widget')
}

const RootComponent =
  label === 'widget'
    ? Widget
    : label === 'tray-menu'
      ? TrayMenu
      : label === 'reminder'
        ? ReminderPopup
        : App

createApp(RootComponent).use(createPinia()).mount('#app')
