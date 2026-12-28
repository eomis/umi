import { defineConfig } from 'vitest/config'
import vue from '@vitejs/plugin-vue'
import tailwindcss from '@tailwindcss/vite'
import { fileURLToPath } from 'node:url'
export default defineConfig({
  plugins: [vue(), tailwindcss()],
  resolve: { alias: { '@': fileURLToPath(new URL('./src', import.meta.url)) } },
  clearScreen: false,
  server: {
    host: '127.0.0.1',
    port: 1420,
    strictPort: true,
    watch: { ignored: ['**/src-tauri/**', '**/.tools/**'] },
  },
  build: {
    target: ['es2020', 'safari15.4', 'chrome105'],
    rollupOptions: { output: { manualChunks: { markdown: ['marked'] } } },
  },
  test: { include: ['tests/unit/**/*.test.ts'] },
})
