import { defineConfig } from 'vite'
import react from '@vitejs/plugin-react'
import path from 'path'

const host = process.env.TAURI_DEV_HOST

export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  root: '.',
  esbuild: {
    drop: ['debugger'],
    pure: ['console.log', 'console.debug'],
  },
  build: {
    target: 'esnext',
    minify: 'esbuild',
    rollupOptions: {
      input: {
        main: path.resolve(__dirname, 'index.html'),
      },
      output: {
        manualChunks(id) {
          const p = id.replace(/\\/g, '/')
          if (!p.includes('/node_modules/')) return undefined
          if (p.includes('/node_modules/monaco-editor/') || p.includes('/node_modules/@monaco-editor/')) {
            return 'vendor-monaco'
          }
          if (p.includes('/node_modules/@mui/material/') || p.includes('/node_modules/@emotion/')) {
            return 'vendor-mui'
          }
          if (p.includes('/node_modules/@tanstack/react-query/')) {
            return 'vendor-query'
          }
          if (p.includes('/node_modules/i18next') || p.includes('/node_modules/react-i18next/')) {
            return 'vendor-i18n'
          }
          if (
            p.includes('/node_modules/react/') ||
            p.includes('/node_modules/react-dom/') ||
            p.includes('/node_modules/react-router')
          ) {
            return 'vendor-react'
          }
          return undefined
        },
      },
    },
  },
  server: {
    port: 5173,
    strictPort: true,
    host: host || false,
    hmr: host
      ? {
          protocol: 'ws',
          host,
          port: 5173,
        }
      : undefined,
    watch: {
      ignored: ['**/src-tauri/**', '**/target/**'],
    },
  },
  optimizeDeps: {
    entries: ['index.html'],
  },
})
