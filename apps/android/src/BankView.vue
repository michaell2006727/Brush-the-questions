<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import QuestionTable from './QuestionTable.vue'
import { auth, message, type OriginalQuestion } from './auth'
const props=defineProps<{bankId:string}>()
const items=ref<OriginalQuestion[]>([]), total=ref(0), error=ref(''), busy=ref(false)
const responses=ref<Record<string,string[]>>({})
const results=ref<Record<string,'correct'|'incorrect'|'ungraded'>>({})
function selected(q:OriginalQuestion, value:string) {
  const previous=responses.value[q.id] ?? []
  responses.value[q.id]=q.type === 'multi_choice'
    ? (previous.includes(value) ? previous.filter(a=>a!==value) : [...previous,value])
    : [value]
}
function fill(q:OriginalQuestion, index:number, event:Event) {
  const values=responses.value[q.id] ?? []
  values[index]=(event.target as HTMLInputElement).value
  responses.value[q.id]=values
}
function submit(q:OriginalQuestion) {
  if (!q.can_grade) { results.value[q.id]='ungraded'; return }
  const values=responses.value[q.id] ?? []
  const normalize=(value:string)=>value.normalize('NFKC').trim().toUpperCase()
  const truth=(value:string)=>/^(对|正确|√|✓|TRUE|T)$/.test(normalize(value)) ? '对' :
    /^(错|错误|×|✗|FALSE|F)$/.test(normalize(value)) ? '错' : normalize(value)
  const choices=(value:string)=>[...normalize(value).replace(/[\s,、;]/g,'')].sort().join('')
  let correct:boolean
  if (q.blanks?.length) {
    correct=q.blanks.every((blank,index)=>normalize(values[index] ?? '')===normalize(blank.answer))
  } else if (q.type==='true_false') {
    correct=truth(values[0] ?? '')===truth(q.answer)
  } else if (q.type==='single_choice' || q.type==='multi_choice') {
    correct=choices(values.join(''))===choices(q.answer)
  } else {
    correct=normalize(values[0] ?? '')===normalize(q.answer)
  }
  results.value[q.id]=correct ? 'correct' : 'incorrect'
}
const pictures=ref<Record<string,string>>({})
const source=ref<OriginalQuestion|null>(null)
const evidence=ref<{text:string;location:Record<string,unknown>}[]>([]), evidenceOffset=ref(0), showingEvidence=ref(false)
const evidenceImages=ref<string[]>([])
const evidenceWarnings=ref<string[]>([])
const visibleEvidence=computed(()=>evidence.value.slice(evidenceOffset.value,evidenceOffset.value+30))
function locationText(loc:Record<string,unknown>) {
  const line = loc.line ? ` · 第 ${loc.line} 行` : ''
  if (loc.kind === 'pdf') return `第 ${loc.page} 页${line}`
  if (loc.kind === 'table') return `${loc.sheet} · 第 ${loc.row} 行`
  const cell = loc.table ? ` · 表 ${loc.table} 第 ${loc.row} 行第 ${loc.cell} 列` : ''
  return `Word 第 ${loc.paragraph} 段${line}${cell}`
}
async function openEvidence() {try {const result=await auth.bankEvidence(props.bankId);evidence.value=result.blocks ?? [];evidenceImages.value=result.images ?? [];evidenceWarnings.value=result.warnings ?? [];evidenceOffset.value=0;showingEvidence.value=true} catch(e){error.value=message(e)}}
const types:Record<string,string>={single_choice:'单选题',multi_choice:'多选题',true_false:'判断题',fill_blank:'填空题',short_answer:'简答题'}
async function load() {
  if(busy.value) return
  busy.value=true;error.value=''
  try {const result=await auth.questions(props.bankId,items.value.length);items.value.push(...result.items);total.value=result.total}
  catch(e){error.value=message(e)}finally{busy.value=false}
}
async function picture(id:string) {
  try {const image=await auth.asset(props.bankId,id);if(image.media_type==='image/png')pictures.value[id]='data:image/png;base64,'+image.data}
  catch(e){error.value=message(e)}
}
onMounted(load)
</script>
<template>
  <section class="bank-view">
    <p class="summary">共 {{total}} 题 · 原题与已有答案</p><button class="light-button" @click="openEvidence">核对提取原文</button>
    <p v-if="error" role="alert">{{error}}</p>
    <article v-for="(q,index) in items" :key="q.id">
      <div class="meta">{{index+1}} · {{types[q.type] || q.type}}</div>
      <h2>{{q.practice_stem ?? q.stem}}</h2>
      <QuestionTable v-if="q.table?.blanks?.length" :table="q.table" />
      <QuestionTable v-for="(table, index) in q.tables" :key="index" :table="table" />
      <template v-for="(option, index) in q.options" :key="index">
        <div v-if="option.table"><p>{{option.label}}.</p><QuestionTable :table="option.table" /></div>
        <p v-else>{{option.label}}. {{option.text}}</p>
      </template>
      <fieldset v-if="!results[q.id]">
        <legend>作答</legend>
        <template v-if="q.blanks?.length">
          <label v-for="(blank,i) in q.blanks" :key="blank.number">空 {{blank.number}} <input @input="fill(q,i,$event)" /></label>
        </template>
        <template v-else-if="q.type==='true_false' || q.type==='single_choice' || q.type==='multi_choice'">
          <button v-for="label in (q.type==='true_false' ? ['对','错'] : q.options.map(o=>o.label))" :key="label"
            type="button" :aria-pressed="responses[q.id]?.includes(label) ?? false" @click="selected(q,label)">{{label}}</button>
        </template>
        <input v-else aria-label="作答内容" @input="fill(q,0,$event)" />
        <button type="button" :disabled="!responses[q.id]?.some(value=>value.trim())" @click="submit(q)">提交答案</button>
      </fieldset>
      <p v-else role="status">{{ results[q.id]==='correct' ? '回答正确' : results[q.id]==='incorrect' ? '回答错误' : '本题暂不自动判分' }}</p>
      <div v-if="q.issues.length" class="issues"><strong>需核对</strong><p v-for="issue in q.issues" :key="issue">{{issue}}</p></div>
      <details v-if="results[q.id]" open><summary>已有答案与原解析</summary><p>答案：{{q.answer || '待补充'}}</p><p v-if="q.analysis">原解析：{{q.analysis}}</p><QuestionTable v-if="q.table" :table="{rows:q.table.rows}" /></details>
      <button class="light-button" @click="source=q">查看来源</button>
      <div v-for="id in q.images" :key="id"><button v-if="!pictures[id]" class="light-button" @click="picture(id)">查看原图 / 页面</button><img v-else :src="pictures[id]" alt="原文图片或页面" loading="lazy"></div>
    </article>
    <button v-if="items.length<total || error" class="light-button" :disabled="busy" @click="load">{{busy?'加载中…':'继续加载'}}</button>
    <p v-else-if="busy">加载中…</p>
    <div v-if="source" class="source"><button class="light-button" @click="source=null">关闭来源</button><h2>原文位置</h2><p v-if="source.chapter">{{source.chapter}}</p><p v-for="(loc,i) in source.sources" :key="i">{{locationText(loc)}}</p></div>
    <div v-if="showingEvidence" class="source"><button class="light-button" @click="showingEvidence=false">关闭原文</button><p>包含未归属内容 · 共 {{evidence.length}} 段</p><p v-for="warning in evidenceWarnings" :key="warning">{{warning}}</p><div v-for="id in evidenceImages" :key="id"><button v-if="!pictures[id]" class="light-button" @click="picture(id)">查看文档原图 / 页面</button><img v-else :src="pictures[id]" alt="文档原图或页面"></div><article v-for="(b,i) in visibleEvidence" :key="i"><small>{{locationText(b.location)}}</small><p>{{b.text}}</p></article><button class="light-button" :disabled="evidenceOffset===0" @click="evidenceOffset=Math.max(0,evidenceOffset-30)">上一页</button><button class="light-button" :disabled="evidenceOffset+30>=evidence.length" @click="evidenceOffset+=30">下一页</button></div>
  </section>
</template>
<style scoped>
fieldset{display:flex;flex-wrap:wrap;gap:8px} fieldset button[aria-pressed=true]{background:#222;color:#fff}.summary,.meta{color:#626773;font-size:13px}.bank-view article{background:#fafbfc;padding:16px;border-radius:16px;margin:12px 0;display:grid;gap:9px}.bank-view h2{font-size:17px;line-height:1.6;margin:0;white-space:pre-wrap;overflow-wrap:anywhere}.bank-view p{margin:0;white-space:pre-wrap;line-height:1.6;overflow-wrap:anywhere}.bank-view details{padding:10px 0}.issues{padding:10px;background:#f3eee4;border-radius:8px;font-size:13px}.bank-view img{max-width:100%;height:auto}.bank-view button{min-height:44px}.source{position:fixed;inset:8% 5%;background:white;z-index:6;padding:20px;border:1px solid #ddd;border-radius:16px;overflow:auto;box-shadow:0 0 0 100vmax #0006}.source pre{white-space:pre-wrap;overflow-wrap:anywhere}
</style>
