<script setup lang="ts">
import { onMounted, ref, watch } from 'vue'
import { invoke, isTauri } from '@tauri-apps/api/core'
import { auth, message, type ImportJob } from './auth'

type NativeDocument = { canceled: true } | { filename: string; size: number; data?: string }
const selected = ref<{ name: string; file?: File; data?: string } | null>(null)
const native = isTauri()
const feedback = ref('')
const mode = ref<'direct' | 'agent' | null>(null)
const maxBytes = 10 * 1024 * 1024
const supported = /\.(docx|xlsx|pdf)$/i
const jobs = ref<ImportJob[]>([])
const busy = ref(false)
const uploading = ref(false)
const retryUpload = ref(false)
const listError = ref('')
const needsMode = ref(false)
const fileInput = ref<HTMLInputElement | null>(null)
const deleting = ref<ImportJob | null>(null)
let requestId = ''
watch([selected, mode], () => {
  requestId = ''
  retryUpload.value = false
}, { flush: 'sync' })

async function load() {
  try {
    jobs.value = await auth.importJobs()
    listError.value = ''
  } catch (error) {
    listError.value = message(error)
  }
}

function encode(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader()
    reader.onerror = () => reject(reader.error)
    reader.onload = () => resolve(String(reader.result).split(',')[1] ?? '')
    reader.readAsDataURL(file)
  })
}

async function upload() {
  const file = selected.value
  const selectedMode = mode.value
  if (!file || !selectedMode || busy.value) return
  busy.value = true
  uploading.value = true
  feedback.value = ''
  try {
    requestId ||= Array.from(crypto.getRandomValues(new Uint8Array(16)), byte =>
      byte.toString(16).padStart(2, '0')).join('')
    const data = file.file ? await encode(file.file) : file.data ?? ''
    await auth.uploadImport({ request_id: requestId, filename: file.name, mode: selectedMode, data })
    selected.value = null
    await load()
  } catch (error) {
    const code = (error as { code?: string }).code
    if (code === 'ENCRYPTED_IMPORT_FILE') feedback.value = '文件已加密，请解除密码保护后重新选择。'
    else if (code === 'INVALID_IMPORT_FILE' || code === 'INVALID_INPUT') {
      feedback.value = '文件格式或内容无效，请检查后重新选择。'
    } else {
      retryUpload.value = true
      feedback.value = code === 'UNAUTHORIZED' ? message(error) : '上传未确认，请重试。'
    }
  } finally {
    uploading.value = false
    busy.value = false
  }
}

async function changeJob(job: ImportJob) {
  if (busy.value) return
  busy.value = true
  feedback.value = ''
  try {
    const updated = await (job.status === 'uploaded' ? auth.cancelImport(job.id) : auth.retryImport(job.id))
    jobs.value = jobs.value.map(row => row.id === job.id ? updated : row)
  } catch (error) {
    feedback.value = message(error)
  } finally {
    busy.value = false
  }
}

async function deleteRecord() {
  const job = deleting.value
  if (!job || busy.value) return
  busy.value = true
  feedback.value = ''
  try {
    await auth.hideImport(job.id)
    jobs.value = jobs.value.filter(row => row.id !== job.id)
    deleting.value = null
  } catch (error) { feedback.value = message(error); deleting.value = null }
  finally { busy.value = false }
}

function chooseMode(value: 'direct' | 'agent') {
  mode.value = value
  needsMode.value = false
}

function chooseFile() {
  if (!mode.value) { needsMode.value = true; return }
  needsMode.value = false
  if (native) void pick()
  else fileInput.value?.click()
}

onMounted(() => { void load() })

function selectFile(event: Event) {
  const input = event.target as HTMLInputElement
  const file = input.files?.[0]
  input.value = ''
  if (!file) return
  validateFile(file.name, file.size, { name: file.name, file })
}

async function pick() {
  if (busy.value) return
  busy.value = true
  try {
    const file = await invoke<NativeDocument>('import_pick')
    if ('canceled' in file) return
    validateFile(file.filename, file.size, { name: file.filename, data: file.data })
  } catch (error) {
    feedback.value = message(error)
  } finally {
    busy.value = false
  }
}

function validateFile(name: string, size: number, file: NonNullable<typeof selected.value>) {
  selected.value = null
  feedback.value = ''
  if (/\.(doc|xls)$/i.test(name)) {
    feedback.value = '请先将旧版 Word 或 Excel 文件转换为 .docx 或 .xlsx。'
  } else if (!supported.test(name)) {
    feedback.value = '请选择 PDF、DOCX 或 XLSX 文件。'
  } else if (size === 0 || size > maxBytes) {
    feedback.value = '文件须大于 0 字节且不超过 10 MB。'
  } else {
    selected.value = file
  }
}
</script>

<template>
  <section class="import-form">
    <div class="mode-grid" role="radiogroup" aria-label="生成方式">
      <button class="mode-card" type="button" role="radio" :aria-checked="mode === 'direct'" :disabled="busy" @click="chooseMode('direct')">
        <span class="mode-icon" aria-hidden="true"><svg viewBox="0 0 32 32"><path d="M18 2 5 18h9l-1 12 14-17h-9z"/></svg></span>
        <span class="mode-copy"><strong>直接生成题库</strong><span>从文件整理原题和已有答案</span></span>
      </button>
      <button class="mode-card" type="button" role="radio" :aria-checked="mode === 'agent'" :disabled="busy" @click="chooseMode('agent')">
        <span class="mode-icon" aria-hidden="true"><svg viewBox="0 0 32 32"><path d="M16 3v5M13.5 3a2.5 2.5 0 1 1 5 0 2.5 2.5 0 0 1-5 0ZM8 10h16a4 4 0 0 1 4 4v10a4 4 0 0 1-4 4H8a4 4 0 0 1-4-4V14a4 4 0 0 1 4-4ZM4 16H2v7h2m24-7h2v7h-2"/><circle cx="11" cy="19" r="1"/><circle cx="21" cy="19" r="1"/></svg></span>
        <span class="mode-copy"><strong>AI 生成题库</strong><span>复杂排版，力求识别更完整</span></span>
      </button>
    </div>
    <button class="file-card" type="button" :disabled="busy" @click="chooseFile">
      <svg viewBox="0 0 32 32" aria-hidden="true"><path d="M7 2h12l7 7v18a3 3 0 0 1-3 3H7a3 3 0 0 1-3-3V5a3 3 0 0 1 3-3Zm12 0v8h7M9 17h12M9 22h8"/></svg>
      <strong>选择文件</strong><span>支持 PDF、DOCX、XLSX，最大 10 MB</span>
    </button>
    <input v-if="!native" ref="fileInput" hidden type="file" accept=".pdf,.docx,.xlsx,.doc,.xls" @change="selectFile">
    <p v-if="needsMode" class="guidance" role="alert"><span aria-hidden="true">ⓘ</span> 请先选择生成方式</p>
    <p v-if="selected" class="selected" role="status">已选择：{{ selected.name }}</p>
    <p v-if="feedback" class="feedback-message" role="alert">{{ feedback }}</p>
    <p v-if="mode === 'agent' && selected" class="agent-notice">本次只上传到应用服务器。使用外部服务前会说明发送范围和可能费用，并另行征得你的同意。</p>
    <button v-if="selected && mode" class="primary" type="button" :disabled="busy" @click="upload">{{ uploading ? '正在上传…' : retryUpload ? '重试上传' : '上传文件' }}</button>
    <h2 class="history-title">导入记录</h2>
    <p v-if="listError" role="status">{{ listError }} <button type="button" @click="load">重新加载</button></p>
    <p v-else-if="!jobs.length" class="empty-history">暂无导入记录</p>
    <ul v-if="jobs.length" aria-label="导入任务">
      <li v-for="job in jobs" :key="job.id">
        <svg class="record-icon" viewBox="0 0 32 32" aria-hidden="true"><path d="M7 2h12l7 7v18a3 3 0 0 1-3 3H7a3 3 0 0 1-3-3V5a3 3 0 0 1 3-3Zm12 0v8h7"/></svg>
        <div class="record-info"><strong>{{ job.filename }}</strong><span>{{ job.status === 'uploaded' ? '已上传，待解析' : '已取消' }} · {{ job.mode === 'direct' ? '直接生成' : 'AI 生成' }}</span></div>
        <div class="record-actions"><button type="button" :disabled="busy" @click="changeJob(job)">{{ job.status === 'uploaded' ? '取消任务' : '重试任务' }}</button><button type="button" :disabled="busy" @click="deleting = job">删除</button></div>
      </li>
    </ul>
    <div v-if="deleting" class="dialog-backdrop" @click.self="deleting = null">
      <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="delete-title"><h2 id="delete-title">删除导入记录？</h2><p>仅移除这条记录，原文件和已生成的题库会保留。</p><div><button type="button" :disabled="busy" @click="deleting = null">取消</button><button type="button" :disabled="busy" @click="deleteRecord">{{ busy ? '处理中…' : '删除记录' }}</button></div></div>
    </div>
  </section>
</template>

<style scoped>
.import-form { padding-top:18px; }
.mode-grid { display:grid; grid-template-columns:repeat(2,minmax(0,1fr)); gap:8px; }
.mode-card { min-width:0; min-height:68px; padding:9px 7px; border:1px solid #bfc1c6; border-radius:11px; background:#fafbfc80; color:#141517; display:flex; align-items:center; gap:7px; text-align:left; }
.mode-card[aria-checked="true"] { border-color:#242529; background:#e8e9ed; box-shadow:inset 0 0 0 1px #242529; }
.mode-card svg,.file-card svg,.record-icon { fill:none; stroke:currentColor; stroke-width:1.8; stroke-linecap:round; stroke-linejoin:round; }
.mode-icon { width:34px; height:34px; flex:none; border-radius:50%; background:#eceef1; display:grid; place-items:center; }
.mode-card svg { width:22px; height:22px; }
.mode-copy { min-width:0; display:flex; flex-direction:column; gap:3px; }
.mode-copy strong { font-size:clamp(12px,3.2vw,14px); line-height:1.25; }
.mode-copy > span { font-size:clamp(10px,2.6vw,11px); line-height:1.35; color:#555965; overflow-wrap:anywhere; }
.file-card { margin-top:18px; min-height:130px; width:100%; border:1.5px dashed #555861; border-radius:15px; background:transparent; color:inherit; display:flex; flex-direction:column; align-items:center; justify-content:center; gap:7px; }
.file-card svg { width:39px; height:39px; }
.file-card strong { font-size:19px; }.file-card span { font-size:13px; color:#555965; }
.guidance { text-align:center; margin:8px 0 0; font-size:14px; color:#353943; }.guidance span { margin-right:5px; }
.selected,.agent-notice,.feedback-message { color:#555965; font-size:13px; line-height:1.5; overflow-wrap:anywhere; }.feedback-message { color:#a52a2a; }
.import-form .primary { margin-top:12px; }
.history-title { margin:25px 4px 14px; font-size:20px; }.empty-history { color:#777b84; font-size:14px; margin:0 4px; }
ul { list-style:none; padding:0; margin:0; display:grid; gap:9px; }
li { background:#fafbfc; border-radius:16px; padding:14px 12px; display:flex; align-items:center; gap:10px; box-shadow:0 5px 16px #2025300b; }
.record-icon { width:28px; height:28px; flex:none; }.record-info { min-width:0; flex:1; display:grid; gap:4px; }.record-info strong { font-size:15px; overflow-wrap:anywhere; }.record-info span { color:#555965; font-size:12px; line-height:1.4; }.record-actions { display:flex; gap:5px; }.record-actions button { border:0; border-radius:99px; min-height:40px; padding:4px 9px; white-space:nowrap; background:#f0f1f4; font-size:12px; font-weight:600; }
.dialog-backdrop { position:fixed; z-index:10; inset:0; padding:24px; display:grid; place-items:center; background:#0007; }.dialog { width:min(100%,330px); padding:22px; border-radius:20px; background:#fafbfc; }.dialog h2 { font-size:19px; }.dialog p { font-size:14px; line-height:1.6; color:#555965; }.dialog div { display:flex; justify-content:flex-end; gap:10px; }.dialog button { min-height:44px; border:0; padding:0 15px; border-radius:99px; }.dialog button:last-child { background:#171717; color:white; }
@media (max-width:350px) { li { flex-wrap:wrap; }.record-actions { margin-left:38px; }.mode-card strong { font-size:12px; } }
</style>
