<script setup lang="ts">
import { onMounted, onUnmounted, ref, watch } from 'vue'
import { invoke, isTauri } from '@tauri-apps/api/core'
import { auth, message, type ImportJob } from './auth'

type NativeDocument = { canceled: true } | { filename: string; size: number; data?: string }
const selected = ref<{ name: string; file?: File; data?: string } | null>(null)
const native = isTauri()
const feedback = ref('')
const mode = ref<'direct' | 'agent'>('direct')
const emit = defineEmits<{ openBank: [id: string] }>()
const mappingJob = ref<ImportJob | null>(null)
const preview = ref<{sheet:string;headers:string[];sample_rows:string[][]}[]>([])
const fields = ref<Record<string,string>>({})
const mappingFields = {stem:'题干',answer:'答案',analysis:'原解析',chapter:'章节',type:'题型',A:'选项 A',B:'选项 B',C:'选项 C',D:'选项 D',E:'选项 E',F:'选项 F',G:'选项 G',H:'选项 H'}
let poll: ReturnType<typeof setInterval>
const initialLoading = ref(true)
let loading = false
let active = true
const maxBytes = 10 * 1024 * 1024
const supported = /\.(doc|docx|xls|xlsx|csv|pdf)$/i
const jobs = ref<ImportJob[]>([])
const busy = ref(false)
const uploading = ref(false)
const retryUpload = ref(false)
const listError = ref('')
const fileInput = ref<HTMLInputElement | null>(null)
const deleting = ref<ImportJob | null>(null)
let requestId = ''
watch([selected, mode], () => {
  requestId = ''
  retryUpload.value = false
}, { flush: 'sync' })

async function load() {
  if (loading || !active) return
  loading = true
  try {
    const rows = await auth.importJobs()
    if (!active) return
    jobs.value = rows
    listError.value = ''
  } catch (error) {
    if (active) listError.value = message(error)
  } finally { loading = false; initialLoading.value=false }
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
    const updated = await (['uploaded','queued','processing'].includes(job.status) ? auth.cancelImport(job.id) : auth.retryImport(job.id))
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

function chooseFile() {
  if (native) void pick()
  else fileInput.value?.click()
}

onMounted(() => { void load(); poll = setInterval(() => { if (!busy.value) void load() }, 2000) })
onUnmounted(() => { active = false; clearInterval(poll) })

async function openMapping(job:ImportJob) {
  try { const result=await auth.evidence(job.id); preview.value=result.mapping_preview ?? []; fields.value={}; mappingJob.value=job } catch(e) {feedback.value=message(e)}
}
async function submitMapping() {
  if (!mappingJob.value || busy.value) return
  if (fields.value.stem === undefined || fields.value.stem === '') { feedback.value='请选择题干列。'; return }
  const mapping=Object.fromEntries(Object.entries(fields.value).filter(([,v])=>v!=='').map(([k,v])=>[k,Number(v)]))
  if (new Set(Object.values(mapping)).size !== Object.keys(mapping).length) {feedback.value='同一列不能对应多个字段。';return}
  busy.value=true
  try {await auth.mapImport(mappingJob.value.id,mapping);mappingJob.value=null;await load()} catch(e){feedback.value=message(e)} finally{busy.value=false}
}
const statusText:Record<ImportJob['status'],string>={uploaded:'已上传，待处理',queued:'排队中',processing:'正在解析…',mapping:'请选择表格字段',completed:'已生成题库',partial:'已生成，部分内容需核对',failed:'处理失败',canceled:'已取消'}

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
  if (!supported.test(name)) {
    feedback.value = '请选择 PDF、Word、CSV 或 Excel 文件。'
  } else if (size === 0 || size > maxBytes) {
    feedback.value = '文件须大于 0 字节且不超过 10 MB。'
  } else {
    selected.value = file
  }
}
</script>

<template>
  <section class="import-form">
    <button class="file-card" type="button" :disabled="busy" @click="chooseFile">
      <svg viewBox="0 0 32 32" aria-hidden="true"><path d="M7 2h12l7 7v18a3 3 0 0 1-3 3H7a3 3 0 0 1-3-3V5a3 3 0 0 1 3-3Zm12 0v8h7M9 17h12M9 22h8"/></svg>
      <strong>选择文件</strong><span>从文件整理原题和已有答案</span><span>支持 PDF、Word、CSV、Excel，最大 10 MB</span>
    </button>
    <button class="ai-option" type="button" role="checkbox" :aria-checked="false" :disabled="busy" @click="feedback = 'AI 模式尚未开放，请使用直接导入。'">
      <svg viewBox="0 0 32 32" aria-hidden="true"><path d="M16 3v5M13.5 3a2.5 2.5 0 1 1 5 0 2.5 2.5 0 0 1-5 0ZM8 10h16a4 4 0 0 1 4 4v10a4 4 0 0 1-4 4H8a4 4 0 0 1-4-4V14a4 4 0 0 1 4-4ZM4 16H2v7h2m24-7h2v7h-2"/><circle cx="11" cy="19" r="1"/><circle cx="21" cy="19" r="1"/></svg>
      <span class="ai-copy"><strong>AI 生成题库</strong><span>复杂排版，力求识别更完整</span></span><span class="ai-radio" :class="{ checked: mode === 'agent' }" aria-hidden="true"></span>
    </button>
    <input v-if="!native" ref="fileInput" hidden type="file" accept=".pdf,.docx,.xlsx,.doc,.xls,.csv" @change="selectFile">
    <p v-if="selected" class="selected" role="status">已选择：{{ selected.name }}</p>
    <p v-if="feedback" class="feedback-message" role="alert">{{ feedback }}</p>
    <p v-if="mode === 'agent' && selected" class="agent-notice">本次只上传到应用服务器。使用外部服务前会说明发送范围和可能费用，并另行征得你的同意。</p>
    <button v-if="selected && mode" class="primary" type="button" :disabled="busy" @click="upload">{{ uploading ? '正在上传…' : retryUpload ? '重试上传' : '上传文件' }}</button>
    <h2 class="history-title">导入记录</h2>
    <p v-if="listError" role="status">{{ listError }} <button type="button" @click="load">重新加载</button></p>
    <p v-else-if="initialLoading" class="empty-history" role="status">正在加载导入记录…</p>
    <p v-else-if="!jobs.length" class="empty-history">暂无导入记录</p>
    <ul v-if="jobs.length" aria-label="导入任务">
      <li v-for="job in jobs" :key="job.id">
        <svg class="record-icon" viewBox="0 0 32 32" aria-hidden="true"><path d="M7 2h12l7 7v18a3 3 0 0 1-3 3H7a3 3 0 0 1-3-3V5a3 3 0 0 1 3-3Zm12 0v8h7"/></svg>
        <div class="record-info"><strong>{{ job.filename }}</strong><span>{{ statusText[job.status] }} · {{ job.mode === 'direct' ? '直接生成' : 'AI 生成' }}</span></div>
        <div class="record-actions"><button v-if="job.bank_id" type="button" @click="emit('openBank', job.bank_id)">查看题库</button><button v-if="job.status === 'mapping'" type="button" @click="openMapping(job)">选择字段</button><button v-if="['uploaded','queued','processing','canceled','failed'].includes(job.status)" type="button" :disabled="busy" @click="changeJob(job)">{{ ['uploaded','queued','processing'].includes(job.status) ? '取消任务' : '重试任务' }}</button><button class="record-delete" type="button" :disabled="busy" @click="deleting = job">删除</button></div>
      <p v-if="job.error" class="job-error">{{job.error}}</p><p v-if="job.question_count" class="job-error">{{job.question_count}} 题 · {{job.issue_count}} 题需核对</p></li>
    </ul>
    <section v-if="mappingJob" class="mapping-panel"><h2>选择表格字段</h2><p>各工作表需使用相同列顺序。</p><details v-for="p in preview" :key="p.sheet"><summary>{{p.sheet}}</summary><pre>{{p.headers}}
{{p.sample_rows}}</pre></details><label v-for="(label,key) in mappingFields" :key="key">{{label}}<select v-model="fields[key]"><option value="">不使用</option><option v-for="(h,i) in preview[0]?.headers" :key="i" :value="String(i)">{{i+1}} · {{h || '未命名列'}}</option></select></label><button class="light-button" :disabled="busy" @click="submitMapping">确认字段并继续</button><button class="light-button" @click="mappingJob=null">取消</button></section>
    <div v-if="deleting" class="dialog-backdrop" @click.self="deleting = null">
      <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="delete-title"><h2 id="delete-title">删除导入记录？</h2><p>仅移除这条记录，原文件和已生成的题库会保留。</p><div><button type="button" :disabled="busy" @click="deleting = null">取消</button><button type="button" :disabled="busy" @click="deleteRecord">{{ busy ? '处理中…' : '删除记录' }}</button></div></div>
    </div>
  </section>
</template>

<style scoped>
.import-form { padding-top:18px; }
.ai-option svg,.file-card svg,.record-icon { fill:none; stroke:currentColor; stroke-width:1.8; stroke-linecap:round; stroke-linejoin:round; }
.ai-option { margin-top:12px; width:100%; min-height:68px; border:0; border-radius:16px; background:#fafbfc; color:inherit; display:flex; align-items:center; gap:14px; padding:12px 16px; text-align:left; box-shadow:0 5px 16px #2025300b; }
.ai-option svg { width:30px; height:30px; flex:none; }
.ai-copy { min-width:0; flex:1; display:grid; gap:4px; }.ai-copy strong { font-size:16px; }.ai-copy > span { color:#555965; font-size:12px; line-height:1.4; }
.ai-radio { width:20px; height:20px; border:1.5px solid #696d77; border-radius:50%; display:grid; place-items:center; flex:none; }.ai-radio.checked { border-color:#171717; }.ai-radio.checked::after { content:''; width:10px; height:10px; border-radius:50%; background:#171717; }
.file-card { min-height:160px; width:100%; border:1.5px dashed #555861; border-radius:15px; background:transparent; color:inherit; display:flex; flex-direction:column; align-items:center; justify-content:center; gap:7px; padding:14px 6px; }
.file-card svg { width:39px; height:39px; }
.file-card strong { font-size:19px; }.file-card span { font-size:13px; color:#555965; }
.selected,.agent-notice,.feedback-message { color:#555965; font-size:13px; line-height:1.5; overflow-wrap:anywhere; }.feedback-message { color:#a52a2a; }
.import-form .primary { margin-top:12px; }
.history-title { margin:25px 4px 14px; font-size:20px; }.empty-history { color:#777b84; font-size:14px; margin:0 4px; }
ul { list-style:none; padding:0; margin:0; display:grid; gap:9px; }
li { flex-wrap:wrap; background:#fafbfc; border-radius:16px; padding:14px 12px; display:flex; align-items:center; gap:10px; box-shadow:0 5px 16px #2025300b; }
.record-icon { width:28px; height:28px; flex:none; }.record-info { min-width:0; flex:1; display:grid; gap:4px; }.record-info strong { font-size:15px; overflow-wrap:anywhere; }.record-info span { color:#555965; font-size:12px; line-height:1.4; }.record-actions { display:flex; flex-wrap:wrap; gap:8px; flex-basis:100%; margin-left:38px; }.record-actions button { border:0; border-radius:99px; min-height:44px; padding:6px 14px; color:#171717; white-space:nowrap; background:#f0f1f4; font-size:12px; font-weight:600; }
.record-actions .record-delete{background:transparent;color:#93404a;}
.dialog-backdrop { position:fixed; z-index:10; inset:0; padding:24px; display:grid; place-items:center; background:#0007; }.dialog { width:min(100%,330px); padding:22px; border-radius:20px; background:#fafbfc; }.dialog h2 { font-size:19px; }.dialog p { font-size:14px; line-height:1.6; color:#555965; }.dialog div { display:flex; justify-content:flex-end; gap:10px; }.dialog button { min-height:44px; border:0; padding:0 15px; border-radius:99px; }.dialog button:last-child { background:#171717; color:white; }
@media (max-width:350px) { li { flex-wrap:wrap; }.record-actions { margin-left:38px; } }
</style>

<style scoped>
.job-error{flex-basis:100%;margin:0 0 0 38px;color:#666;font-size:12px}.mapping-panel{padding:16px;background:#fff;border-radius:16px;margin:12px 0}.mapping-panel label{display:flex;justify-content:space-between;align-items:center;gap:12px;margin:8px 0}.mapping-panel select{max-width:65%;min-height:44px;font:inherit}.mapping-panel pre{white-space:pre-wrap;overflow-wrap:anywhere}.file-card:focus:not(:focus-visible),.ai-option:focus:not(:focus-visible){outline:none}
</style>
