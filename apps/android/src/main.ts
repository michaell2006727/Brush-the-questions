import { createApp } from 'vue'
import App from './App.vue'
import './style.css'

createApp(App).mount('#app')

// Show the approved cover once per WebView, never on foreground resume.
window.setTimeout(() => {
  document.getElementById('launch-cover')?.remove()
  document.getElementById('app')?.removeAttribute('inert')
}, Math.max(0, 1500 - performance.now()))
