<script setup lang="ts">
import { computed, watch } from 'vue'
import { api } from '../api/commands'
import ResultToast from '../components/ResultToast.vue'
import ScanStatusBar from '../components/ScanStatusBar.vue'
import SessionCard from '../components/SessionCard.vue'
import { useFeedback } from '../composables/useFeedback'
import { useIdentification } from '../composables/useIdentification'
import { useKeyboardWedge } from '../composables/useKeyboardWedge'
import { useSession } from '../composables/useSession'
import { useUiStore } from '../stores/ui'
import type { ReaderKind } from '../types/api'

const ui = useUiStore()
const { lastEvent, readerStatus, lastError } = useIdentification()
const { session, refresh, reset } = useSession()
const { toast, success, error, info } = useFeedback()

// 键盘楔只在当前适配器需要焦点时挂载
useKeyboardWedge({
  enabled: () => ui.readerKind === 'barcode-keyboard',
  onScan: async (raw) => {
    try {
      await api.submitScan(raw)
    } catch (e) {
      error((e as Error).message)
    }
  },
  onError: (msg) => info(msg),
})

const canConfirm = computed(() => session.value?.phase === 'bothReady')
const phaseHint = computed(() => session.value?.hint || '请扫描借书卡或图书')

watch(lastError, (e) => {
  if (e) error(e.message)
})

async function confirm() {
  try {
    const receipt = await api.confirmBorrow()
    success(`借阅成功：${receipt.bookTitle} → ${receipt.borrowerName}，应还 ${receipt.dueAt.slice(0, 10)}`)
    await refresh()
  } catch (e) {
    error((e as Error).message)
  }
}

async function cancel() {
  await reset()
  info('会话已清空')
}

async function onKindChange(kind: ReaderKind) {
  try {
    const health = await api.switchReader(kind)
    ui.readerKind = kind
    success(`已切换到 ${kind}，状态：${health.running ? '在线' : '离线'}`)
  } catch (e) {
    error((e as Error).message)
  }
}
</script>

<template>
  <div>
    <h2>借书台</h2>
    <ScanStatusBar :status="readerStatus" :last-event="lastEvent" />

    <div class="panel row" style="justify-content: space-between">
      <div class="row">
        <span class="muted">识别方式</span>
        <select :value="ui.readerKind" @change="onKindChange(($event.target as HTMLSelectElement).value as ReaderKind)">
          <option value="barcode-keyboard">USB 扫码枪</option>
          <option value="mock">模拟识别</option>
          <option value="nfc-pcsc">NFC 读卡器</option>
        </select>
      </div>
      <button class="btn ghost" @click="cancel">清空会话</button>
    </div>

    <div class="panel">
      <SessionCard :session="session" />
      <div class="hint" :class="{ ready: canConfirm }" style="margin-top: 16px">{{ phaseHint }}</div>
      <div class="row" style="margin-top: 16px">
        <button class="btn" :disabled="!canConfirm" @click="confirm">确认借阅</button>
        <span class="muted">支持先扫书后刷卡；60 秒无操作自动清空</span>
      </div>
    </div>

    <ResultToast :toast="toast" />
  </div>
</template>
