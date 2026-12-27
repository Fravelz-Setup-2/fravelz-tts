import { recordarTema } from '@fravelz/vue'
import { createPinia } from 'pinia'
import { createApp } from 'vue'
import App from './App.vue'
import { ipc } from './lib/ipc'
import { useSettings } from './stores/settings'
import './styles/main.css'

// Antes que nada: Rust espera este aviso para mostrar la ventana.
recordarTema(ipc.rememberTheme)
const app = createApp(App).use(createPinia())
// Se espera a las preferencias para no mostrar un motor o una voz que luego cambien.
await useSettings().load()
app.mount('#app')
