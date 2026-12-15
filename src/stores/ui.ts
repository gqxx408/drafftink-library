import { defineStore } from 'pinia'
import { ref } from 'vue'
import type { ReaderKind } from '../types/api'

export type Tab = 'borrow' | 'return' | 'books' | 'borrowers' | 'loans' | 'settings'

export const useUiStore = defineStore('ui', () => {
  const tab = ref<Tab>('borrow')
  const readerKind = ref<ReaderKind>('barcode-keyboard')
  const soundEnabled = ref(true)

  function setTab(next: Tab) { tab.value = next }

  return { tab, readerKind, soundEnabled, setTab }
})
