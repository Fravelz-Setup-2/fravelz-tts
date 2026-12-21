import { defineConfig } from '@playwright/test'

// Prueba dist/ tal cual se empaqueta. Usa el Chrome del sistema, para no descargar otro.
export default defineConfig({
  testDir: 'tests/ui',
  outputDir: '/tmp/fravelz-tts-playwright',
  use: { channel: 'chrome', baseURL: 'http://localhost:4197', locale: 'es', viewport: { width: 960, height: 680 } },
  webServer: {
    command: 'npm run build && npx vite preview --port 4197 --strictPort',
    port: 4197,
  },
})
