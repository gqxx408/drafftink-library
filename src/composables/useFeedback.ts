// 音效 / 提示反馈（设计文档 §9.3），不依赖网络
import { ref } from 'vue'

// 极短的提示音用 WebAudio 合成，避免引入音频资源文件
let ctx: AudioContext | null = null
function beep(freq: number, durationMs: number) {
  try {
    ctx ??= new AudioContext()
    const osc = ctx.createOscillator()
    const gain = ctx.createGain()
    osc.frequency.value = freq
    gain.gain.value = 0.08
    osc.connect(gain).connect(ctx.destination)
    osc.start()
    gain.gain.exponentialRampToValueAtTime(0.0001, ctx.currentTime + durationMs / 1000)
    osc.stop(ctx.currentTime + durationMs / 1000)
  } catch {
    // 音频不可用时静默降级
  }
}

export function useFeedback() {
  const toast = ref<{ kind: 'success' | 'error' | 'info'; text: string } | null>(null)
  let timer: ReturnType<typeof setTimeout> | undefined

  function show(kind: 'success' | 'error' | 'info', text: string, sound = true) {
    toast.value = { kind, text }
    if (sound) {
      if (kind === 'success') beep(880, 120)
      else if (kind === 'error') beep(220, 200)
    }
    if (timer) clearTimeout(timer)
    timer = setTimeout(() => { toast.value = null }, 4000)
  }

  function success(text: string) { show('success', text) }
  function error(text: string) { show('error', text) }
  function info(text: string) { show('info', text, false) }

  return { toast, show, success, error, info }
}
