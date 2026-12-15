// 统一识别接入（设计文档 §5.8）
// 所有页面只依赖本 composable 与 loan://session-updated，没有任何一处判断当前是条码还是 NFC。
import { listen } from '@tauri-apps/api/event'
import { onMounted, onUnmounted, ref } from 'vue'
import type { IdentificationEvent, ReaderHealth, SessionView } from '../types/api'

export function useIdentification() {
  const lastEvent = ref<IdentificationEvent | null>(null)
  const session = ref<SessionView | null>(null)
  const readerStatus = ref<ReaderHealth | null>(null)
  const lastError = ref<{ code: string; message: string } | null>(null)
  const unlisteners: Array<() => void> = []

  onMounted(async () => {
    unlisteners.push(await listen<IdentificationEvent>('ident://detected', (e) => {
      lastEvent.value = e.payload
    }))
    unlisteners.push(await listen<SessionView>('loan://session-updated', (e) => {
      session.value = e.payload
    }))
    unlisteners.push(await listen<ReaderHealth>('reader://status-changed', (e) => {
      readerStatus.value = e.payload
    }))
    unlisteners.push(await listen<{ code: string; message: string }>('loan://error', (e) => {
      lastError.value = e.payload
    }))
  })

  onUnmounted(() => unlisteners.forEach((fn) => fn()))

  return { lastEvent, session, readerStatus, lastError }
}
