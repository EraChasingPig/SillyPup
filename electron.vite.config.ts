import { defineConfig, externalizeDepsPlugin } from 'electron-vite'
import react from '@vitejs/plugin-react'
import { resolve } from 'path'

export default defineConfig({
  main: {
    plugins: [externalizeDepsPlugin()]
  },
  preload: {
    plugins: [externalizeDepsPlugin()]
  },
  renderer: {
    resolve: {
      alias: {
        '@renderer': resolve('src/renderer/src')
      }
    },
    plugins: [react()],
    build: {
      rollupOptions: {
        input: {
          index: resolve('src/renderer/index.html'),
          bubble: resolve('src/renderer/bubble.html'),
          prompt: resolve('src/renderer/prompt.html'),
          apple: resolve('src/renderer/apple.html'),
          memo: resolve('src/renderer/memo.html')
        }
      }
    }
  }
})
