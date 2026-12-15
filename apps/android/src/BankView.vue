<script setup lang="ts">
import { computed, nextTick, onMounted, ref } from 'vue'
import QuestionTable from './QuestionTable.vue'
import { auth, message, type OriginalQuestion } from './auth'
const props=defineProps<{bankId:string}>()
const items=ref<OriginalQuestion[]>([]), total=ref(0), error=ref(''), busy=ref(false)
const position=ref(0), sheetOpen=ref(false), sheetTitle=ref<HTMLElement|null>(null)
const current=computed(()=>items.value[position.value])
const submittedCount=computed(()=>Object.keys(results.value).length)
function jump(index:number) { position.value=index; sheetOpen.value=false }
async function openSheet() { sheetOpen.value=true; await nextTick(); sheetTitle.value?.focus() }
const responses=ref<Record<string,string[]>>({})
type Result = 'correct'|'incorrect'|'ungraded'|'self-pending'|'self-correct'|'self-incorrect'
const results=ref<Record<string,Result>>({})
const informationalIssues = new Set(['题内填写的答案需核对', '无题号拆分待核对', 'PDF 阅读顺序待核对', '逐空提取的题内答案需核对'])
function canSelfJudge(q:OriginalQuestion) { return q.type==='short_answer' && !!q.answer.trim() && q.issues.every(issue=>informationalIssues.has(issue)) }
function answerChoices(q:OriginalQuestion) { return new Set(q.answer.normalize('NFKC').toUpperCase().replace(/[\s,、;]/g,'').split('')) }
function optionState(q:OriginalQuestion, label:string) {
  if (!results.value[q.id] || !q.can_grade) return ''
  return answerChoices(q).has(label) ? 'correct-option' : responses.value[q.id]?.includes(label) ? 'incorrect-option' : ''
}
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
  if (q.type==='short_answer') { results.value[q.id]=canSelfJudge(q) ? 'self-pending' : 'ungraded'; return }
  if (!q.can_grade || !q.answer.trim()) { results.value[q.id]='ungraded'; return }
  const values=responses.value[q.id] ?? []
  const normalize=(value:string)=>value.trim()
  const normalizeChoice=(value:string)=>value.normalize('NFKC').trim().toUpperCase()
  const truth=(value:string)=>/^(对|正确|√|✓|TRUE|T)$/.test(normalizeChoice(value)) ? '对' :
    /^(错|错误|×|✗|FALSE|F)$/.test(normalizeChoice(value)) ? '错' : normalizeChoice(value)
  const choices=(value:string)=>[...normalizeChoice(value).replace(/[\s,、;]/g,'')].sort().join('')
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
  try {
    do {
      const result=await auth.questions(props.bankId,items.value.length)
      if (!result.items.length && items.value.length < result.total) throw new Error('题目加载未完成，请重试')
      items.value.push(...result.items);total.value=result.total
    } while (items.value.length < total.value)
  }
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
    <div class="practice-head"><p class="summary">{{items.length ? position+1 : 0}} / {{total}} · 顺序练习</p><button class="light-button" type="button" :disabled="!items.length" @click="openSheet">答题卡</button></div>
    <p class="save-hint">本次作答仅在当前页面保留，退出后不会保存</p><button class="light-button" @click="openEvidence">核对提取原文</button>
    <p v-if="error" role="alert">{{error}}</p>
    <article v-if="current" :key="current.id"><template v-for="(q,index) in [current]" :key="q.id">
      <div class="meta">{{position+1}} · {{types[q.type] || q.type}}</div>
      <h2>{{q.practice_stem ?? q.stem}}</h2>
      <QuestionTable v-if="q.table?.blanks?.length" :table="q.table" />
      <QuestionTable v-for="(table, index) in q.tables" :key="index" :table="table" />
      <template v-for="(option, index) in q.options" :key="index">
        <div class="option-card" :class="optionState(q,option.label)"><p>{{option.label}}. {{option.text}}</p><QuestionTable v-if="option.table" :table="option.table" /></div>
      </template>
      <fieldset v-if="!results[q.id]">
        <legend>作答</legend>
        <template v-if="q.blanks?.length">
          <label v-for="(blank,i) in q.blanks" :key="blank.number">空 {{blank.number}} <input :value="responses[q.id]?.[i] ?? ''" @input="fill(q,i,$event)" /></label>
        </template>
        <template v-else-if="q.type==='true_false' || q.type==='single_choice' || q.type==='multi_choice'">
          <button v-for="label in (q.type==='true_false' ? ['对','错'] : q.options.map(o=>o.label))" :key="label"
            type="button" :aria-pressed="responses[q.id]?.includes(label) ?? false" @click="selected(q,label)">{{label}}</button>
        </template>
        <input v-else aria-label="作答内容" :value="responses[q.id]?.[0] ?? ''" @input="fill(q,0,$event)" />
        <button type="button" :disabled="!responses[q.id]?.some(value=>value.trim())" @click="submit(q)">提交答案</button>
      </fieldset>
      <p v-else role="status">{{ results[q.id]==='correct' ? '回答正确' : results[q.id]==='incorrect' ? '回答错误' : results[q.id]==='self-correct' ? '自判正确' : results[q.id]==='self-incorrect' ? '自判错误' : results[q.id]==='self-pending' ? '请对照参考答案自行判断' : '本题暂不自动判分' }}</p>
      <div v-if="q.issues.length" class="issues"><strong>需核对</strong><p v-for="issue in q.issues" :key="issue">{{issue}}</p></div>
      <details v-if="results[q.id]" open><summary>已有答案与原解析</summary><p>答案：{{q.answer || '待补充'}}</p><p v-if="q.analysis">原解析：{{q.analysis}}</p><QuestionTable v-if="q.table" :table="{rows:q.table.rows}" /></details>
      <div v-if="results[q.id]==='self-pending'" class="self-judge"><button type="button" @click="results[q.id]='self-correct'">我答对了</button><button type="button" @click="results[q.id]='self-incorrect'">我答错了</button><span>也可暂不判断</span></div>
      <button class="light-button" @click="source=q">查看来源</button>
      <div v-for="id in q.images" :key="id"><button v-if="!pictures[id]" class="light-button" @click="picture(id)">查看原图 / 页面</button><img v-else :src="pictures[id]" alt="原文图片或页面" loading="lazy"></div>
    </template></article>
    <div v-if="current" class="practice-dock"><button type="button" :disabled="position===0" @click="jump(position-1)">上一题</button><button type="button" :disabled="position+1>=items.length" @click="jump(position+1)">下一题</button></div>
    <div v-if="sheetOpen" class="sheet-backdrop" @click.self="sheetOpen=false" @keydown.esc="sheetOpen=false"><section class="answer-sheet" role="dialog" aria-modal="true" aria-labelledby="sheet-title"><div class="handle"></div><div class="practice-head"><h2 id="sheet-title" ref="sheetTitle" tabindex="-1">答题卡</h2><small>已提交 {{submittedCount}} / {{total}}</small></div><div class="answer-grid"><button v-for="(question,i) in items" :key="question.id" type="button" class="tile" :class="{draft: responses[question.id]?.some(v=>v.trim()), done: !!results[question.id]}" :aria-current="position===i ? 'true' : undefined" :aria-label="`第 ${i+1} 题，${results[question.id] ? '已提交' : responses[question.id]?.some(v=>v.trim()) ? '已选未提交' : '未答'}`" @click="jump(i)">{{i+1}}</button></div><p class="legend">白色：未答　灰色：已选未提交　黑色：已提交</p><button class="sheet-close" type="button" @click="sheetOpen=false">关闭</button></section></div>
    <button v-if="items.length<total || error" class="light-button" :disabled="busy" @click="load">{{busy?'加载中…':'继续加载'}}</button>
    <p v-else-if="busy">加载中…</p>
    <div v-if="source" class="source"><button class="light-button" @click="source=null">关闭来源</button><h2>原文位置</h2><p v-if="source.chapter">{{source.chapter}}</p><p v-for="(loc,i) in source.sources" :key="i">{{locationText(loc)}}</p></div>
    <div v-if="showingEvidence" class="source"><button class="light-button" @click="showingEvidence=false">关闭原文</button><p>包含未归属内容 · 共 {{evidence.length}} 段</p><p v-for="warning in evidenceWarnings" :key="warning">{{warning}}</p><div v-for="id in evidenceImages" :key="id"><button v-if="!pictures[id]" class="light-button" @click="picture(id)">查看文档原图 / 页面</button><img v-else :src="pictures[id]" alt="文档原图或页面"></div><article v-for="(b,i) in visibleEvidence" :key="i"><small>{{locationText(b.location)}}</small><p>{{b.text}}</p></article><button class="light-button" :disabled="evidenceOffset===0" @click="evidenceOffset=Math.max(0,evidenceOffset-30)">上一页</button><button class="light-button" :disabled="evidenceOffset+30>=evidence.length" @click="evidenceOffset+=30">下一页</button></div>
  </section>
</template>
<style scoped>
fieldset{display:flex;flex-wrap:wrap;gap:8px} fieldset button[aria-pressed=true]{background:#222;color:#fff}.summary,.meta{color:#626773;font-size:13px}.bank-view article{background:#fafbfc;padding:16px;border-radius:16px;margin:12px 0;display:grid;gap:9px}.bank-view h2{font-size:17px;line-height:1.6;margin:0;white-space:pre-wrap;overflow-wrap:anywhere}.bank-view p{margin:0;white-space:pre-wrap;line-height:1.6;overflow-wrap:anywhere}.bank-view details{padding:10px 0}.issues{padding:10px;background:#f3eee4;border-radius:8px;font-size:13px}.bank-view img{max-width:100%;height:auto}.bank-view button{min-height:44px}.source{position:fixed;inset:8% 5%;background:white;z-index:6;padding:20px;border:1px solid #ddd;border-radius:16px;overflow:auto;box-shadow:0 0 0 100vmax #0006}.source pre{white-space:pre-wrap;overflow-wrap:anywhere}
</style>

<style scoped>
.practice-head{display:flex;align-items:center;justify-content:space-between;gap:12px}.save-hint{font-size:12px;color:#737780;margin:6px 0 12px!important}.practice-dock{display:flex;gap:8px;padding:10px 0}.practice-dock button,.sheet-close{flex:1;min-height:44px;border:0;border-radius:999px;background:#242527;color:#fff;font-weight:700}.practice-dock button:disabled{background:#e1e3e7;color:#606269}.sheet-backdrop{position:fixed;inset:0;background:#13151a55;z-index:10;display:flex;align-items:flex-end;justify-content:center;animation:fade-in .18s ease-out}.answer-sheet{width:min(100%,460px);max-height:85dvh;overflow:auto;background:#fafbfc;border-radius:24px 24px 0 0;padding:9px 17px calc(16px + env(safe-area-inset-bottom));animation:sheet-in .19s ease-out}.answer-sheet h2{margin:0}.handle{width:38px;height:4px;margin:0 auto 13px;border-radius:10px;background:#c9cad1}.answer-grid{display:grid;grid-template-columns:repeat(6,minmax(0,1fr));gap:8px;margin-top:14px}.tile{border-radius:8px;aspect-ratio:1;border:1px solid #bfc1c9;background:#fff;color:#171717;font-weight:700}.tile.draft{background:#d9dbe1}.tile.done{background:#242527;color:white;border-color:#242527}.tile[aria-current]{outline:2px solid #626773;outline-offset:2px}.legend{font-size:12px;text-align:center;margin:14px 0!important}.sheet-close{width:100%}@keyframes fade-in{from{opacity:0}}@keyframes sheet-in{from{transform:translateY(22px);opacity:.65}}@media(prefers-reduced-motion:reduce){.sheet-backdrop,.answer-sheet{animation:none}}
</style>

<style scoped>
.option-card{border:1px solid #d5d7df;border-radius:10px;padding:9px 11px;background:#fff}.option-card.correct-option{background:#e4f5e5;border-color:#bfe0c1}.option-card.incorrect-option{background:#fbe8e8;border-color:#edc6ca}.self-judge{display:flex;gap:8px;align-items:center;flex-wrap:wrap}.self-judge span{color:#666;font-size:13px}
</style>
