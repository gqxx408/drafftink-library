<script setup lang="ts">
import { api } from './api/commands'
import { onMounted } from 'vue'
import BooksView from './views/BooksView.vue'
import BorrowView from './views/BorrowView.vue'
import BorrowersView from './views/BorrowersView.vue'
import LoansView from './views/LoansView.vue'
import ReturnView from './views/ReturnView.vue'
import SettingsView from './views/SettingsView.vue'
import { useUiStore, type Tab } from './stores/ui'

const ui = useUiStore()
const tabs: Array<{ key: Tab; label: string }> = [
  { key: 'borrow', label: '借书台' },
  { key: 'return', label: '还书台' },
  { key: 'books', label: '图书管理' },
  { key: 'borrowers', label: '读者管理' },
  { key: 'loans', label: '借阅记录' },
  { key: 'settings', label: '设置' },
]

onMounted(async () => {
  try {
    const cfg = await api.getAppConfig()
    ui.readerKind = cfg.reader.mode
  } catch {
    // 后端尚未就绪时忽略
  }
})
</script>

<template>
  <div class="app-shell">
    <aside class="sidebar">
      <h1>📚 图书管理</h1>
      <button v-for="t in tabs" :key="t.key" :class="{ active: ui.tab === t.key }" @click="ui.setTab(t.key)">
        {{ t.label }}
      </button>
    </aside>
    <main class="main">
      <BorrowView v-if="ui.tab === 'borrow'" />
      <ReturnView v-else-if="ui.tab === 'return'" />
      <BooksView v-else-if="ui.tab === 'books'" />
      <BorrowersView v-else-if="ui.tab === 'borrowers'" />
      <LoansView v-else-if="ui.tab === 'loans'" />
      <SettingsView v-else-if="ui.tab === 'settings'" />
    </main>
  </div>
</template>
