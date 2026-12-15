<script setup lang="ts">
import { onMounted, reactive, ref } from 'vue'
import { api } from '../api/commands'
import ResultToast from '../components/ResultToast.vue'
import { useFeedback } from '../composables/useFeedback'
import type { Book, CodeType, PageQuery } from '../types/api'

const { toast, success, error } = useFeedback()
const books = ref<Book[]>([])
const total = ref(0)
const query = reactive<PageQuery>({ keyword: '', limit: 50, offset: 0 })
const editing = ref<Partial<Book> & { title: string } | null>(null)
const csvText = ref('')
const identifiers = ref<{ code: string; codeType: string; entityType: string }[]>([])

const columns = [
  { key: 'id', label: 'ID' },
  { key: 'title', label: '书名' },
  { key: 'author', label: '作者' },
  { key: 'isbn', label: 'ISBN' },
  { key: 'status', label: '状态' },
]

async function load() {
  try {
    const r = await api.listBooks(query)
    books.value = r.items
    total.value = r.total
  } catch (e) {
    error((e as Error).message)
  }
}

onMounted(load)

function startCreate() {
  editing.value = { title: '' }
}

function startEdit(b: Book) {
  editing.value = { ...b }
}

async function save() {
  if (!editing.value) return
  try {
    await api.upsertBook(editing.value)
    success('图书已保存')
    editing.value = null
    await load()
  } catch (e) {
    error((e as Error).message)
  }
}

async function showIdentifiers(b: Book) {
  try {
    identifiers.value = await api.listIdentifiers('BOOK', b.id)
  } catch (e) {
    error((e as Error).message)
  }
}

async function bindCode(b: Book) {
  const code = prompt('输入条码或 NFC UID')
  if (!code) return
  const type = (prompt('码类型（BARCODE / NFC_UID / QR_CODE / RFID）', 'BARCODE') || 'BARCODE') as CodeType
  try {
    // 先读取该书已有的标识，判断是否为首码（主码）；避免异步竞态
    const existing = await api.listIdentifiers('BOOK', b.id)
    await api.bindIdentifier(code, type, 'BOOK', b.id, existing.length === 0)
    success('绑定成功')
    await showIdentifiers(b)
  } catch (e) {
    error((e as Error).message)
  }
}

async function doImport() {
  if (!csvText.value.trim()) return
  try {
    const r = await api.importCsv('book', csvText.value)
    success(`导入 ${r.ok} 条${r.errors.length ? `，${r.errors.length} 条失败` : ''}`)
    csvText.value = ''
    await load()
  } catch (e) {
    error((e as Error).message)
  }
}

function nextPage() { query.offset = (query.offset ?? 0) + (query.limit ?? 50); load() }
function prevPage() { query.offset = Math.max(0, (query.offset ?? 0) - (query.limit ?? 50)); load() }
</script>

<template>
  <div>
    <h2>图书管理</h2>
    <div class="panel row">
      <input v-model="query.keyword" placeholder="搜索书名 / ISBN / 作者" @keyup.enter="load" />
      <button class="btn" @click="load">查询</button>
      <button class="btn ghost" @click="startCreate">新增图书</button>
    </div>

    <div v-if="editing" class="panel grid">
      <div class="field"><label>书名</label><input v-model="editing.title" /></div>
      <div class="row">
        <div class="field"><label>作者</label><input v-model="editing.author" /></div>
        <div class="field"><label>ISBN</label><input v-model="editing.isbn" /></div>
        <div class="field"><label>出版社</label><input v-model="editing.publisher" /></div>
        <div class="field"><label>分类</label><input v-model="editing.category" /></div>
      </div>
      <div class="row">
        <button class="btn" @click="save">保存</button>
        <button class="btn ghost" @click="editing = null">取消</button>
      </div>
    </div>

    <div class="panel">
      <table>
        <thead><tr><th v-for="c in columns" :key="c.key">{{ c.label }}</th><th>操作</th></tr></thead>
        <tbody>
          <tr v-for="b in books" :key="b.id">
            <td>{{ b.id }}</td><td>{{ b.title }}</td><td>{{ b.author || '—' }}</td>
            <td>{{ b.isbn || '—' }}</td><td>{{ b.status }}</td>
            <td class="row">
              <button class="btn ghost" @click="startEdit(b)">编辑</button>
              <button class="btn ghost" @click="bindCode(b)">绑定码</button>
            </td>
          </tr>
          <tr v-if="books.length === 0"><td colspan="6" class="muted" style="text-align:center">暂无数据</td></tr>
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

    <div v-if="identifiers.length" class="panel">
      <h3 style="margin-top:0">已绑定标识</h3>
      <div class="row mono"><span v-for="id in identifiers" :key="id.code" class="badge">{{ id.codeType }}: {{ id.code }}</span></div>
    </div>

    <div class="panel">
      <h3 style="margin-top:0">CSV 批量导入（title,isbn,author）</h3>
      <textarea v-model="csvText" rows="4" style="width:100%;padding:10px;border:1px solid var(--line);border-radius:8px" placeholder="三体,9787536692930,刘慈欣"></textarea>
      <div class="row" style="margin-top:8px"><button class="btn" @click="doImport">导入</button></div>
    </div>

    <ResultToast :toast="toast" />
  </div>
</template>
