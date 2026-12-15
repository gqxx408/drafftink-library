// 扫码枪键盘楔监听（设计文档 §9.2）—— 唯一与硬件耦合的前端代码
import { onMounted, onUnmounted } from 'vue'
import { friendlyMessage } from '../api/client'

const DEFAULT_MAX_GAP_MS = 50
const DEFAULT_MIN_LEN = 6

export function isEditableTarget(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) return false
  const tag = target.tagName.toLowerCase()
  if (tag === 'input' || tag === 'textarea' || tag === 'select') return true
  // jsdom 不实现 isContentEditable，用属性兜底，保证始终返回布尔值
  return Boolean(target.isContentEditable) || target.getAttribute('contenteditable') === 'true'
}

export interface WedgeOptions {
  maxGapMs?: number
  minLen?: number
  onScan: (raw: string) => void
  onError?: (msg: string) => void
  enabled?: () => boolean
}

export function useKeyboardWedge(options: WedgeOptions) {
  const maxGap = options.maxGapMs ?? DEFAULT_MAX_GAP_MS
  const minLen = options.minLen ?? DEFAULT_MIN_LEN
  let buffer = ''
  let lastAt = 0

  const onKeyDown = (e: KeyboardEvent) => {
    if (options.enabled && !options.enabled()) return
    if (isEditableTarget(e.target)) return // 不影响正常输入

    const now = performance.now()
    if (now - lastAt > maxGap) buffer = ''
    lastAt = now

    if (e.key === 'Enter') {
      const code = buffer.trim()
      buffer = ''
      if (code.length >= minLen) {
        options.onScan(code)
      } else if (code.length > 0) {
        options.onError?.(friendlyMessage('E_IDENT_EMPTY'))
      }
      return
    }
    if (e.key.length === 1) buffer += e.key
  }

  onMounted(() => window.addEventListener('keydown', onKeyDown))
  onUnmounted(() => window.removeEventListener('keydown', onKeyDown))

  return { onKeyDown }
}
