import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'

// En dev, /api et /health sont relayés vers l'API Rust.
export default defineConfig({
  plugins: [react()],
  server: {
    proxy: {
      '/api': 'http://127.0.0.1:8080',
      '/health': 'http://127.0.0.1:8080',
    },
  },
})
