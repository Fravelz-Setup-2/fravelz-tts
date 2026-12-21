import { temaSinDestello } from '@fravelz/vue/vite'
import tailwindcss from '@tailwindcss/vite'
import vue from '@vitejs/plugin-vue'
import { fileURLToPath } from 'node:url'
import { defineConfig } from 'vitest/config'

export default defineConfig({
  plugins: [vue(), tailwindcss(), temaSinDestello()],
  // El kit se instala por ruta: sin esto habría una segunda copia de Vue.
  resolve: { dedupe: ['vue', '@tauri-apps/api'] },
  clearScreen: false,
  server: {
    port: 1437,
    strictPort: true,
    // Las fuentes salen del kit, que está fuera del proyecto.
    fs: { allow: ['.', fileURLToPath(new URL('../../fravelz-ui', import.meta.url))] },
    watch: { ignored: ['**/src-tauri/**', '**/.edge-venv/**'] },
  },
  // La CSP no admite fuentes ni imágenes incrustadas en el CSS.
  build: { target: 'safari17', assetsInlineLimit: 0 },
  test: { environment: 'happy-dom', include: ['tests/unit/**/*.test.ts'] },
})
