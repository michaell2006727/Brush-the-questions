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
    <button v-if="native" class="light-button" type="button" :disabled="busy" @click="pick">选择文件</button>
    <label v-else>
      选择文件
      <input type="file" aria-label="选择文件" accept=".pdf,.docx,.xlsx,.doc,.xls" :disabled="busy" @change="selectFile">
    </label>
    <p v-if="selected" role="status">{{ selected.name }}</p>
    <p v-if="feedback" role="alert">{{ feedback }}</p>
    <fieldset :disabled="busy">
      <legend>导入方式</legend>
      <label><input v-model="mode" type="radio" value="direct"> 直接生成题库</label>
      <label><input v-model="mode" type="radio" value="agent"> Agent 辅助生成题库</label>
    </fieldset>
    <p v-if="mode === 'agent'">本次只上传到应用服务器。使用外部服务前会说明发送范围和可能费用，并另行征得你的同意。</p>
    <button v-if="selected && mode" class="primary" type="button" :disabled="busy" @click="upload">{{ uploading ? '正在上传…' : retryUpload ? '重试上传' : '上传文件' }}</button>
    <p v-if="listError" role="status">{{ listError }} <button type="button" @click="load">重新加载</button></p>
    <ul v-if="jobs.length" aria-label="导入任务">
      <li v-for="job in jobs" :key="job.id">
        <strong>{{ job.filename }}</strong>
        <p>{{ job.mode === 'direct' ? '直接导入' : 'Agent 辅助' }}</p>
        <p>{{ job.status === 'uploaded' ? '已上传，待解析' : '已取消' }}</p>
        <button class="light-button" type="button" :disabled="busy" @click="changeJob(job)">{{ job.status === 'uploaded' ? '取消任务' : '重试任务' }}</button>
      </li>
    </ul>
  </section>
</template>

<style scoped>
.import-form { display: grid; gap: 12px; }
fieldset { display: grid; gap: 8px; border: 1px solid #dce0e6; border-radius: 11px; padding: 12px; }
ul { list-style: none; padding: 0; display: grid; gap: 8px; }
li { background: white; border-radius: 11px; padding: 12px; overflow-wrap: anywhere; }
li p { color: #575b65; }
</style>
