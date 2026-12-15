import { defineConfig } from 'vite'
import vue from '@vitejs/plugin-vue'

export default defineConfig({
  plugins: [vue()],
  // Tauri 在 tauri.conf.json 的 devUrl 已指定端口；此处显式固定以便一致
  server: {
    port: 5173,
    strictPort: true,
  },
})
