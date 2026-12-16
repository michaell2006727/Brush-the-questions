// Adapted from Exameow frontend/vite.config.ts, baseline 17246a5.
// Vue client only; same-origin browser development uses the local API.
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
  server: {
    port: 5273,
    strictPort: true,
    proxy: {
      '/api/v1': { target: process.env.BRUSH_DEV_API_URL || 'http://127.0.0.1:18331' },
    },
  },
  envPrefix: ['VITE_'],
})
