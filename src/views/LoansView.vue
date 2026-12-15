<script setup lang="ts">
import { onMounted, reactive, ref } from 'vue'
import { api } from '../api/commands'
import ResultToast from '../components/ResultToast.vue'
import { useFeedback } from '../composables/useFeedback'
import type { Loan, PageQuery } from '../types/api'

const { toast, success, error } = useFeedback()
const rows = ref<Loan[]>([])
const total = ref(0)
const query = reactive<PageQuery>({ status: 'OPEN', limit: 50, offset: 0 })
const onlyOverdue = ref(false)

async function load() {
  try {
    const q = { ...query, onlyOverdue: onlyOverdue.value }
    const r = onlyOverdue.value ? await api.listOverdue(q) : await api.listLoans(q)
    rows.value = r.items
    total.value = r.total
  } catch (e) { error((e as Error).message) }
}
onMounted(load)

async function renew(l: Loan) {
  try {
    const updated = await api.renewLoan(l.id)
    success(`续借成功，新到期日 ${updated.dueAt.slice(0, 10)}`)
    await load()
  } catch (e) { error((e as Error).message) }
}

function nextPage() { query.offset = (query.offset ?? 0) + (query.limit ?? 50); load() }
function prevPage() { query.offset = Math.max(0, (query.offset ?? 0) - (query.limit ?? 50)); load() }
</script>

<template>
  <div>
    <h2>借阅记录</h2>
    <div class="panel row">
      <select v-model="query.status" @change="load">
        <option value="OPEN">在借</option><option value="RETURNED">已还</option>
        <option value="OVERDUE">逾期</option><option value="">全部</option>
      </select>
      <label class="row"><input type="checkbox" v-model="onlyOverdue" @change="load" /> 仅看逾期</label>
      <button class="btn ghost" @click="load">刷新</button>
    </div>
    <div class="panel">
      <table>
        <thead><tr><th>ID</th><th>书名</th><th>读者</th><th>借出</th><th>到期</th><th>状态</th><th>续借</th><th>操作</th></tr></thead>
        <tbody>
          <tr v-for="l in rows" :key="l.id">
            <td>{{ l.id }}</td><td>{{ l.bookTitle }}</td><td>{{ l.borrowerName }}</td>
            <td>{{ l.borrowedAt.slice(0, 10) }}</td><td>{{ l.dueAt.slice(0, 10) }}</td>
            <td><span class="badge" :class="l.status === 'OPEN' ? 'ok' : ''">{{ l.status }}</span></td>
            <td>{{ l.renewedCount }}</td>
            <td><button v-if="l.status === 'OPEN'" class="btn ghost" @click="renew(l)">续借</button></td>
          </tr>
          <tr v-if="rows.length === 0"><td colspan="8" class="muted" style="text-align:center">暂无数据</td></tr>
        </tbody>
      </table>
      <div class="pager">
        <span class="muted">共 {{ total }} 条</span>
        <div class="row">
          <button class="btn ghost" :disabled="(query.offset ?? 0) === 0" @click="prevPage">上一页</button>
          <button class="btn ghost" :disabled="(query.offset ?? 0) + (query.limit ?? 50) >= total" @click="nextPage">下一页</button>
        </div>
      </div>
    </div>
    <ResultToast :toast="toast" />
  </div>
</template>
