import { createApp } from 'vue'
import { createPinia } from 'pinia'
import './styles/base.css'

const win = new URLSearchParams(location.search).get('win') ?? 'pet'
document.body.classList.add(`win-${win}`)

async function boot() {
  const pinia = createPinia()
  let Root
  if (win === 'panel') {
    Root = (await import('./windows/panel/PanelApp.vue')).default
  } else if (win === 'mask') {
    Root = (await import('./windows/mask/MaskApp.vue')).default
  } else {
    Root = (await import('./windows/pet/PetApp.vue')).default
  }
  createApp(Root).use(pinia).mount('#app')
}

void boot()
