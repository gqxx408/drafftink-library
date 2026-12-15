// 会话状态订阅（设计文档 §9.1）
import { api } from '../api/commands'
import { onMounted, ref } from 'vue'
import type { SessionView } from '../types/api'

export function useSession() {
  const session = ref<SessionView | null>(null)
  const loading = ref(false)

  async function refresh() {
    session.value = await api.getSession()
  }

  async function reset() {
    await api.resetSession()
    await refresh()
  }

  onMounted(refresh)

  return { session, loading, refresh, reset }
}
