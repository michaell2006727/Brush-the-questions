// Adapted from Exameow frontend/vite.config.ts, baseline 17246a5.
// Only Vue remains; no OCR model downloads, external plugins or API proxy.
import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'
import { fileURLToPath, URL } from 'node:url'
import project from '../../package.json'

export default defineConfig({
  plugins: [vue()],
  define: { 'import.meta.env.VITE_APP_VERSION': JSON.stringify(project.version) },
  base: './',
  publicDir: fileURLToPath(new URL('../../build/client-public', import.meta.url)),
  build: {
    outDir: fileURLToPath(new URL('../../build/client-dist', import.meta.url)),
    emptyOutDir: true,
  },
  clearScreen: false,
  server: { port: 5273, strictPort: true },
  envPrefix: ['VITE_'],
})
