import { createApp } from 'vue'
import { createPinia } from 'pinia'
import App from './App.vue'
import './styles/theme.css'

if (navigator.userAgent.includes('Mac')) {
  document.body.classList.add('is-mac')
}

createApp(App).use(createPinia()).mount('#app')
