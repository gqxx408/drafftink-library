<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { api } from '../api/commands'
import ResultToast from '../components/ResultToast.vue'
import { useFeedback } from '../composables/useFeedback'
import type { AppConfig, AuditLog, ReaderKind, ReaderKindInfo } from '../types/api'

const { toast, success, error } = useFeedback()
const config = ref<AppConfig | null>(null)
const kinds = ref<ReaderKindInfo[]>([])
const backups = ref<string[]>([])
const audit = ref<AuditLog[]>([])
const nfcCsv = ref('')

async function load() {
  try {
    config.value = await api.getAppConfig()
    kinds.value = await api.listReaderKinds()
    backups.value = await api.listBackups()
    audit.value = await api.listAudit(50)
  } catch (e) { error((e as Error).message) }
}
onMounted(load)

async function switchKind(kind: ReaderKind) {
  try {
    const h = await api.switchReader(kind)
    success(`已切换到 ${kind}（${h.running ? '在线' : '离线'}）`)
    await load()
  } catch (e) { error((e as Error).message) }
}

async function saveLoanConfig() {
  if (!config.value) return
  try {
    const next = await api.updateAppConfig({ loan: config.value.loan })
    config.value = next
    success('借阅规则已保存')
  } catch (e) { error((e as Error).message) }
}

async function saveFeedback() {
  if (!config.value) return
  try {
    const next = await api.updateAppConfig({ feedback: config.value.feedback })
    config.value = next
    success('反馈设置已保存')
  } catch (e) { error((e as Error).message) }
}

async function doBackup() {
  try { success(`备份完成：${await api.backupNow()}`); await load() }
  catch (e) { error((e as Error).message) }
}

async function doRestore(name: string) {
  if (!confirm(`确定从 ${name} 恢复？当前数据会先自动备份，恢复后需重启应用。`)) return
  try { await api.restoreBackup(name); success('恢复完成，请重启应用') }
  catch (e) { error((e as Error).message) }
}

async function importNfc() {
  if (!nfcCsv.value.trim()) return
  try {
    const r = await api.importCsv('nfc', nfcCsv.value)
    success(`NFC 绑定导入 ${r.ok} 条${r.errors.length ? `，${r.errors.length} 条失败` : ''}`)
    nfcCsv.value = ''
  } catch (e) { error((e as Error).message) }
}
</script>

<template>
  <div>
    <h2>设置</h2>

    <div class="panel" v-if="config">
      <h3 style="margin-top:0">识别方式</h3>
      <div class="row">
        <button v-for="k in kinds" :key="k.kind" class="btn"
          :class="{ ghost: config.reader.mode !== k.kind }" :disabled="!k.available"
          @click="switchKind(k.kind)">
          {{ k.name }}{{ k.available ? '' : '（未启用）' }}
        </button>
      </div>
      <p class="muted">切换识别方式无需改动业务代码；领域层完全不感知。</p>
    </div>

    <div class="panel grid" v-if="config">
      <h3 style="margin-top:0">借阅规则</h3>
      <div class="row">
        <div class="field"><label>默认借期（天）</label><input v-model.number="config.loan.defaultDays" type="number" min="1" /></div>
        <div class="field"><label>最大续借次数</label><input v-model.number="config.loan.maxRenew" type="number" min="0" /></div>
        <div class="field"><label>默认配额</label><input v-model.number="config.loan.defaultQuota" type="number" min="1" /></div>
        <label class="row"><input type="checkbox" v-model="config.loan.blockOnOverdue" /> 有逾期时禁止借书</label>
      </div>
      <div class="row"><button class="btn" @click="saveLoanConfig">保存借阅规则</button></div>
    </div>

    <div class="panel" v-if="config">
      <h3 style="margin-top:0">反馈</h3>
      <div class="row">
        <label class="row"><input type="checkbox" v-model="config.feedback.sound" /> 播放提示音</label>
        <label class="row"><input type="checkbox" v-model="config.feedback.autoCommit" /> 双就位后自动借阅</label>
        <button class="btn" @click="saveFeedback">保存</button>
      </div>
    </div>

    <div class="panel">
      <h3 style="margin-top:0">NFC 标签绑定导入（uid,entity_type,entity_id）</h3>
      <textarea v-model="nfcCsv" rows="3" style="width:100%;padding:10px;border:1px solid var(--line);border-radius:8px" placeholder="04A61EC0FE,BOOK,1"></textarea>
      <div class="row" style="margin-top:8px"><button class="btn" @click="importNfc">导入绑定</button></div>
    </div>

    <div class="panel">
      <h3 style="margin-top:0">备份与恢复</h3>
      <div class="row"><button class="btn" @click="doBackup">立即备份</button><span class="muted">启动时自动备份，保留最近 7 份</span></div>
      <div class="row" style="margin-top:12px">
        <button v-for="b in backups" :key="b" class="btn ghost" @click="doRestore(b)">恢复 {{ b }}</button>
        <span v-if="backups.length === 0" class="muted">暂无备份</span>
      </div>
    </div>

    <div class="panel">
      <h3 style="margin-top:0">操作审计</h3>
      <table>
        <thead><tr><th>时间</th><th>动作</th><th>实体</th><th>ID</th></tr></thead>
        <tbody>
          <tr v-for="a in audit" :key="a.id">
            <td class="mono">{{ a.createdAt }}</td><td>{{ a.action }}</td>
            <td>{{ a.entityType || '—' }}</td><td>{{ a.entityId ?? '—' }}</td>
          </tr>
          <tr v-if="audit.length === 0"><td colspan="4" class="muted" style="text-align:center">暂无记录</td></tr>
        </tbody>
      </table>
    </div>
    <ResultToast :toast="toast" />
  </div>
</template>
