<script setup lang="ts">
import { onMounted, reactive, ref } from 'vue'
import { api } from '../api/commands'
import ResultToast from '../components/ResultToast.vue'
import { useFeedback } from '../composables/useFeedback'
import type { Borrower, PageQuery } from '../types/api'

const { toast, success, error } = useFeedback()
const rows = ref<Borrower[]>([])
const total = ref(0)
const query = reactive<PageQuery>({ keyword: '', limit: 50, offset: 0 })
const editing = ref<Partial<Borrower> & { name: string } | null>(null)

async function load() {
  try {
    const r = await api.listBorrowers(query)
    rows.value = r.items
    total.value = r.total
  } catch (e) { error((e as Error).message) }
}
onMounted(load)

function save2() { editing.value = { name: '', maxQuota: 3, status: 'ACTIVE' } }
function edit(b: Borrower) { editing.value = { ...b } }

async function save() {
  if (!editing.value) return
  try {
    await api.upsertBorrower(editing.value)
    success('读者已保存'); editing.value = null; await load()
  } catch (e) { error((e as Error).message) }
}

async function importCsvFile(e: Event) {
  const file = (e.target as HTMLInputElement).files?.[0]
  if (!file) return
  const content = await file.text()
  try {
    const r = await api.importCsv('borrower', content)
    success(`导入 ${r.ok} 条${r.errors.length ? `，${r.errors.length} 条失败` : ''}`)
    await load()
  } catch (err) { error((err as Error).message) }
}

function nextPage() { query.offset = (query.offset ?? 0) + (query.limit ?? 50); load() }
function prevPage() { query.offset = Math.max(0, (query.offset ?? 0) - (query.limit ?? 50)); load() }
</script>

<template>
  <div>
    <h2>读者管理</h2>
    <div class="panel row">
      <input v-model="query.keyword" placeholder="搜索姓名 / 班级" @keyup.enter="load" />
      <button class="btn" @click="load">查询</button>
      <button class="btn ghost" @click="save2">新增读者</button>
      <label class="btn ghost">导入 CSV<input type="file" accept=".csv" hidden @change="importCsvFile" /></label>
    </div>

    <div v-if="editing" class="panel grid">
      <div class="row">
        <div class="field"><label>姓名</label><input v-model="editing.name" /></div>
        <div class="field"><label>班级</label><input v-model="editing.className" /></div>
        <div class="field"><label>年级</label><input v-model="editing.grade" /></div>
        <div class="field"><label>可借上限</label><input v-model.number="editing.maxQuota" type="number" min="0" /></div>
        <div class="field"><label>状态</label><select v-model="editing.status"><option>ACTIVE</option><option>SUSPENDED</option><option>GRADUATED</option></select></div>
      </div>
      <div class="row"><button class="btn" @click="save">保存</button><button class="btn ghost" @click="editing = null">取消</button></div>
    </div>

    <div class="panel">
      <table>
        <thead><tr><th>ID</th><th>姓名</th><th>班级</th><th>状态</th><th>可借</th><th>操作</th></tr></thead>
        <tbody>
          <tr v-for="r in rows" :key="r.id">
            <td>{{ r.id }}</td><td>{{ r.name }}</td><td>{{ r.className || '—' }}</td>
            <td><span class="badge" :class="r.status === 'ACTIVE' ? 'ok' : 'warn'">{{ r.status }}</span></td>
            <td>{{ r.maxQuota }}</td>
            <td><button class="btn ghost" @click="edit(r)">编辑</button></td>
          </tr>
          <tr v-if="rows.length === 0"><td colspan="6" class="muted" style="text-align:center">暂无数据</td></tr>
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
