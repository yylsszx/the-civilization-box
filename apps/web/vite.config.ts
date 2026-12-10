import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'

// Dev server binds 0.0.0.0 so the sandbox preview can reach it.
export default defineConfig({
  plugins: [react()],
  server: { host: '0.0.0.0', port: 3000, strictPort: true },
  build: {
    target: 'es2022',
    assetsInlineLimit: 0,
    chunkSizeWarningLimit: 900,
  },
  optimizeDeps: { exclude: ['civ-engine.wasm'] },
})
