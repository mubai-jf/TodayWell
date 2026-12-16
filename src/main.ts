import { createApp } from 'vue'
import { createPinia } from 'pinia'
import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow'
import App from './App.vue'
import Widget from './widget/Widget.vue'
import './styles/theme.css'

if (navigator.userAgent.includes('Mac')) {
  document.body.classList.add('is-mac')
}

const savedFont = localStorage.getItem('tw-font-size')
document.body.dataset.font =
  savedFont === 'medium' || savedFont === 'large' ? savedFont : 'small'

const label = getCurrentWebviewWindow().label
if (label === 'widget') {
  document.body.classList.add('is-widget')
}

createApp(label === 'widget' ? Widget : App)
  .use(createPinia())
  .mount('#app')
