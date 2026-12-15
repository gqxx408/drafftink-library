<script setup lang="ts">
import { api } from '../api/commands'
import ResultToast from '../components/ResultToast.vue'
import ScanStatusBar from '../components/ScanStatusBar.vue'
import { useFeedback } from '../composables/useFeedback'
import { useIdentification } from '../composables/useIdentification'
import { useKeyboardWedge } from '../composables/useKeyboardWedge'
import { useUiStore } from '../stores/ui'

const ui = useUiStore()
const { lastEvent, readerStatus } = useIdentification()
const { toast, success, error } = useFeedback()

useKeyboardWedge({
  enabled: () => ui.readerKind === 'barcode-keyboard',
  onScan: async (raw) => {
    try {
      const r = await api.returnBook(raw)
      success(`还书成功：${r.bookTitle}（${r.borrowerName}）`)
    } catch (e) {
      error((e as Error).message)
    }
  },
})

async function injectMock() {
  const code = prompt('输入要归还的图书条码')
  if (code) {
    try {
      const r = await api.returnBook(code)
      success(`还书成功：${r.bookTitle}`)
    } catch (e) {
      error((e as Error).message)
    }
  }
}
</script>

<template>
  <div>
    <h2>还书台</h2>
    <ScanStatusBar :status="readerStatus" :last-event="lastEvent" />
    <div class="panel">
      <p class="muted">扫描图书条码即可归还，无需借书卡。系统自动找到该书在借记录。</p>
      <div class="row">
        <button class="btn ghost" @click="injectMock">手动输入条码</button>
      </div>
    </div>
    <ResultToast :toast="toast" />
  </div>
</template>
