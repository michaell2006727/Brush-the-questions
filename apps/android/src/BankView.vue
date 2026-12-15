<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref } from 'vue'
import QuestionTable from './QuestionTable.vue'
import { gradeAnswer, answerChoices, type Result } from './grading'
import { auth, message, type OriginalQuestion, type PracticeProgress, type PracticeScope, type PracticeMode, type PracticeSession } from './auth'
const props=defineProps<{bankId:string;bankTitle:string;mode:'顺序练习'|'随机练习'|'章节练习'|'收藏练习'|'背题模式';scope?:PracticeScope;order?:PracticeMode}>()
const emit=defineEmits<{ back: [] }>()
const items=ref<OriginalQuestion[]>([]), total=ref(0), error=ref(''), busy=ref(false)
const position=ref(0), sheetOpen=ref(false), sheetTitle=ref<HTMLElement|null>(null)
const current=computed(()=>items.value[position.value])
const submittedCount=computed(()=>Object.keys(results.value).length)
function jump(index:number) { position.value=index; sheetOpen.value=false; scheduleSave(0) }
async function openSheet() { sheetOpen.value=true; await nextTick(); sheetTitle.value?.focus() }
const responses=ref<Record<string,string[]>>({})
const results=ref<Record<string,Result>>({})
const sessionId=ref(''), serverVersion=ref(0)
const practiceMode=computed(()=>['章节练习','收藏练习'].includes(props.mode) ? (props.order ?? 'sequence') : props.mode==='随机练习' ? 'random' : 'sequence')
function latestSession() { return props.scope ? auth.practiceFind(props.bankId,practiceMode.value,props.scope) : auth.practiceLatest(props.bankId,practiceMode.value) }
const saveStatus=ref<'loading'|'saving'|'saved'|'error'|'conflict'>('loading')
const takeoverConfirm=ref(false), takeoverBusy=ref(false), takeoverError=ref('')
const selfJudgments=ref<Record<string,'self-correct'|'self-incorrect'>>({})
const startRequestId=Array.from(crypto.getRandomValues(new Uint8Array(16)),x=>x.toString(16).padStart(2,'0')).join('')
let active=true, dirty=false, saving=false, saveTimer:ReturnType<typeof setTimeout>|undefined
let pending:{request_id:string;version:number;progress:PracticeProgress}|null=null
function requestId() { return Array.from(crypto.getRandomValues(new Uint8Array(16)),x=>x.toString(16).padStart(2,'0')).join('') }
function progress():PracticeProgress { return {position:position.value,responses:Object.fromEntries(Object.entries(responses.value).map(([id,values])=>[id,[...values]])),submitted:Object.keys(results.value),self_judgments:{...selfJudgments.value}} }
function scheduleSave(delay=500) {
  if (!sessionId.value || saveStatus.value==='conflict') return
  dirty=true
  if (saveStatus.value==='error') return
  saveStatus.value='saving'
  clearTimeout(saveTimer)
  saveTimer=setTimeout(()=>{void flushSave()},delay)
}
async function flushSave() {
  if (saving || !active || saveStatus.value==='conflict' || !sessionId.value) return
  if (!pending && dirty) { pending={request_id:requestId(),version:serverVersion.value,progress:progress()}; dirty=false }
  if (!pending) { saveStatus.value='saved'; return }
  saving=true; saveStatus.value='saving'
  try {
    const saved=await auth.practiceSave(sessionId.value,pending)
    if (!active) return
    pending=null; serverVersion.value=saved.version
    if (saved.current_version!==saved.version) { saveStatus.value='conflict'; return }
    if (dirty) { saving=false; await flushSave(); return }
    saveStatus.value='saved'
  } catch (e) {
    if (active) saveStatus.value=(e as {code?:string}).code==='VERSION_CONFLICT' ? 'conflict' : 'error'
  } finally { saving=false }
}
function retrySave() { if (saveStatus.value==='error') void flushSave() }
function judge(q:OriginalQuestion, value:'self-correct'|'self-incorrect') { selfJudgments.value[q.id]=value; results.value[q.id]=value; scheduleSave(0) }
function applySession(session:PracticeSession) {
  sessionId.value=session.id; serverVersion.value=session.version
  items.value=session.questions; total.value=session.questions.length
  position.value=session.progress.position; responses.value=session.progress.responses
  selfJudgments.value=session.progress.self_judgments ?? {}
  results.value={}
  const byId=new Map(session.questions.map(q=>[q.id,q]))
  for (const id of session.progress.submitted) { const q=byId.get(id); if(q) results.value[id]=selfJudgments.value[id] ?? gradeAnswer(q,responses.value[id] ?? []) }
  saveStatus.value=session.writable ? 'saved' : 'conflict'
}
async function takeOver() {
  if (takeoverBusy.value || saving) return
  takeoverBusy.value=true; takeoverError.value=''
  try {
    const latest=await latestSession()
    if (!active) return
    const taken=await auth.practiceTakeover(latest.id,{request_id:requestId(),version:latest.version})
    if (!active) return
    if (taken.current_version!==taken.version) throw {code:'VERSION_CONFLICT'}
    clearTimeout(saveTimer); pending=null; dirty=false
    applySession({...latest,version:taken.version,writable:true})
    takeoverConfirm.value=false
  } catch(e) {
    if(active) takeoverError.value=(e as {code?:string}).code==='VERSION_CONFLICT' ? '其他设备刚更新了进度，请重试。' : '接管未确认，请检查网络后重试。'
  } finally { if(active) takeoverBusy.value=false }
}
async function recheckForeground() {
  if (document.visibilityState!=='visible' || !sessionId.value || saving || dirty || pending || saveStatus.value!=='saved') return
  try { const latest=await latestSession(); if (active && (latest.id!==sessionId.value || latest.version!==serverVersion.value || !latest.writable)) saveStatus.value='conflict' } catch { /* Retry on the next save or foreground transition. */ }
}

function optionState(q:OriginalQuestion, label:string) {
  if ((!results.value[q.id] && props.mode!=='背题模式') || !q.can_grade) return ''
  const truth=(v:string)=>/^(对|正确|√|✓|TRUE|T)$/i.test(v.trim()) ? '对' : /^(错|错误|×|✗|FALSE|F)$/i.test(v.trim()) ? '错' : v
  const isAnswer=q.type==='true_false' ? truth(q.answer)===label : answerChoices(q).has(label)
  return isAnswer ? 'correct-option' : responses.value[q.id]?.includes(label) ? 'incorrect-option' : ''
}
function selected(q:OriginalQuestion, value:string) {
  const previous=responses.value[q.id] ?? []
  responses.value[q.id]=q.type === 'multi_choice'
    ? (previous.includes(value) ? previous.filter(a=>a!==value) : [...previous,value])
    : [value]
  scheduleSave()
}
function fill(q:OriginalQuestion, index:number, event:Event) {
  const values=responses.value[q.id] ?? []
  values[index]=(event.target as HTMLInputElement).value
  responses.value[q.id]=values
  scheduleSave()
}
function submit(q:OriginalQuestion) { results.value[q.id]=gradeAnswer(q, responses.value[q.id] ?? []); scheduleSave(0) }
const favoriteIds=ref<string[]>([]), favoriteBusy=ref(false), favoriteError=ref('')
async function loadFavorites() {
  if(favoriteBusy.value || !active) return
  favoriteBusy.value=true
  try {const result=await auth.favorites(props.bankId);if(active){favoriteIds.value=result.items;favoriteError.value=''}}
  catch {if(active)favoriteError.value='收藏状态加载失败，请重试。'} finally {if(active)favoriteBusy.value=false}
}
async function toggleFavorite(q:OriginalQuestion) {
  if(favoriteBusy.value || favoriteError.value)return
  favoriteBusy.value=true;const next=!favoriteIds.value.includes(q.id)
  try {await auth.favoriteSet(props.bankId,q.id,next);if(active)favoriteIds.value=next ? [...favoriteIds.value,q.id] : favoriteIds.value.filter(id=>id!==q.id)}
  catch {if(active)favoriteError.value='收藏未确认，请重试。'} finally {if(active)favoriteBusy.value=false}
}
function foreground() { if(document.visibilityState==='visible') {void recheckForeground();void loadFavorites()} }
const pictures=ref<Record<string,string>>({})
const source=ref<OriginalQuestion|null>(null)
const evidence=ref<{text:string;location:Record<string,unknown>}[]>([]), evidenceOffset=ref(0), showingEvidence=ref(false)
const evidenceImages=ref<string[]>([])
const evidenceWarnings=ref<string[]>([])
function closeOverlay() {
  if (sheetOpen.value) { sheetOpen.value=false; return true }
  if (source.value) { source.value=null; return true }
  if (showingEvidence.value) { showingEvidence.value=false; return true }
  return false
}
defineExpose({ closeOverlay })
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
  busy.value=true;error.value='';saveStatus.value='loading'
  try {
    if (props.mode==='背题模式') {
      const rows:OriginalQuestion[]=[];let totalRows=0
      do {const part=await auth.questions(props.bankId,rows.length);totalRows=part.total;if(!part.items.length && rows.length<totalRows)throw new Error('题目加载未完成');rows.push(...part.items)} while(rows.length<totalRows)
      if(active){items.value=rows;total.value=rows.length;saveStatus.value='saved'}
      return
    }
    let session
    try { session=await latestSession() }
    catch(e) { if ((e as {code?:string}).code!=='NOT_FOUND') throw e; session=await auth.practiceStart(props.bankId,startRequestId,practiceMode.value,props.scope) }
    if (!active) return
    applySession(session)
  } catch(e) {if(active){error.value=message(e);saveStatus.value='error'}} finally {if(active) busy.value=false}
}
async function picture(id:string) {
  try {const image=await auth.asset(props.bankId,id);if(image.media_type==='image/png')pictures.value[id]='data:image/png;base64,'+image.data}
  catch(e){error.value=message(e)}
}
onMounted(()=>{void load();void loadFavorites();document.addEventListener('visibilitychange',foreground)})
onUnmounted(()=>{active=false;clearTimeout(saveTimer);document.removeEventListener('visibilitychange',foreground)})
</script>
<template>
  <section class="practice-screen">
    <header class="practice-header"><button class="back" type="button" aria-label="返回题库" @click="emit('back')">‹</button><h1>{{mode}}</h1><button class="sheet-trigger" type="button" :disabled="!items.length" @click="openSheet">答题卡</button></header>
    <div class="progress"><div><span>{{bankTitle}}</span><b>{{items.length ? position+1 : 0}} / {{total}}</b></div><div class="progress-track" role="progressbar" aria-label="练习进度" :aria-valuenow="items.length ? position+1 : 0" :aria-valuemax="total"><i :style="{width: total ? ((position+1)/total*100)+'%' : '0%'}"></i></div></div>
    <main class="question-scroll">
      <p class="save-hint" role="status">{{mode==='背题模式' ? '只读背题，不计入判分和错题统计' : saveStatus==='saved' ? '已保存至服务器' : saveStatus==='loading' ? '正在读取服务器进度…' : saveStatus==='saving' ? '正在保存…' : saveStatus==='conflict' ? '该进度正在其他设备使用，当前为只读。' : '保存失败，点击重试。'}} <button v-if="saveStatus==='error' && sessionId" type="button" @click="retrySave">重试</button></p>
      <div v-if="saveStatus==='conflict'" class="save-hint">
        <button v-if="!takeoverConfirm" type="button" @click="takeoverConfirm=true">接管练习</button>
        <template v-else><p>接管将使用服务器进度，未保存的本机输入会丢失。</p><button type="button" :disabled="takeoverBusy" @click="takeOver">确认接管</button> <button type="button" :disabled="takeoverBusy" @click="takeoverConfirm=false">取消</button></template>
        <p v-if="takeoverError" role="alert">{{takeoverError}}</p>
      </div>
      <p v-if="error" role="alert">{{error}}</p><p v-if="favoriteError" role="alert">{{favoriteError}} <button type="button" @click="loadFavorites">重试</button></p>
      <article v-if="current" class="question-card"><template v-for="q in [current]" :key="q.id">
        <div class="question-top"><span class="tag">{{types[q.type] || q.type}}</span><button class="plain" type="button" @click="source=q">查看来源 ›</button></div>
        <h2 class="stem">{{q.practice_stem ?? q.stem}}</h2>
        <QuestionTable v-if="q.table?.blanks?.length" :table="q.table" />
        <QuestionTable v-for="(table, index) in q.tables" :key="index" :table="table" />
        <div v-for="id in q.images" :key="id"><button v-if="!pictures[id]" class="plain" type="button" @click="picture(id)">查看原图 / 页面</button><img v-else :src="pictures[id]" alt="原文图片或页面" loading="lazy"></div>
        <div v-if="q.issues.length" class="issues"><strong>需核对</strong><p v-for="issue in q.issues" :key="issue">{{issue}}</p></div>
        <div v-if="q.options.length && !q.blanks?.length" class="options">
          <button v-for="option in q.options" :key="option.label" class="option" :class="[optionState(q,option.label), {picked: responses[q.id]?.includes(option.label)}]" type="button" :disabled="mode==='背题模式' || !!results[q.id] || saveStatus==='conflict'" :aria-pressed="responses[q.id]?.includes(option.label) ?? false" @click="selected(q,option.label)"><b class="option-letter">{{option.label}}</b><span class="option-text">{{option.text}}<QuestionTable v-if="option.table" :table="option.table" /></span></button>
        </div>
        <div v-else-if="q.type==='true_false' && !q.blanks?.length" class="options"><button v-for="label in ['对','错']" :key="label" class="option" :class="[optionState(q,label), {picked:responses[q.id]?.includes(label)}]" type="button" :disabled="mode==='背题模式' || !!results[q.id] || saveStatus==='conflict'" :aria-pressed="responses[q.id]?.includes(label) ?? false" @click="selected(q,label)">{{label}}</button></div>
        <div v-if="q.blanks?.length && q.options.length" class="options"><div v-for="option in q.options" :key="option.label" class="option"><b class="option-letter">{{option.label}}</b><span class="option-text">{{option.text}}<QuestionTable v-if="option.table" :table="option.table" /></span></div></div>
        <div v-if="(q.blanks?.length || (!q.options.length && q.type!=='true_false')) && !results[q.id] && mode!=='背题模式'" class="text-inputs"><div v-for="(blank,i) in q.blanks" :key="blank.number" class="blank-field"><span v-if="q.blanks!.length > 1" class="blank-number" aria-hidden="true">{{blank.number}}</span><input :disabled="saveStatus==='conflict'" :aria-label="`第 ${blank.number} 空`" placeholder="请输入答案" :value="responses[q.id]?.[i] ?? ''" @input="fill(q,i,$event)" /></div><textarea v-if="!q.blanks?.length" :disabled="saveStatus==='conflict'" aria-label="作答内容" :value="responses[q.id]?.[0] ?? ''" @input="fill(q,0,$event)"></textarea></div>
        <div v-if="results[q.id] || mode==='背题模式'" class="result-strip" role="status"><b v-if="mode==='背题模式'">参考答案</b><b v-else>{{ results[q.id]==='correct' ? '回答正确' : results[q.id]==='incorrect' ? '回答错误' : results[q.id]==='self-correct' ? '自判正确' : results[q.id]==='self-incorrect' ? '自判错误' : results[q.id]==='self-pending' ? '请对照参考答案自行判断' : '本题暂不自动判分' }}</b><span>{{mode==='背题模式' ? '' : '参考答案 '}}<strong>{{q.answer || '待补充'}}</strong></span></div>
        <div v-if="(results[q.id] || mode==='背题模式') && q.analysis" class="explanation"><h3>原解析</h3><p>{{q.analysis}}</p></div><QuestionTable v-if="(results[q.id] || mode==='背题模式') && q.table" :table="{rows:q.table.rows}" />
        <div v-if="results[q.id]==='self-pending'" class="self-judge"><button type="button" :disabled="saveStatus==='error' || saveStatus==='conflict'" @click="judge(q,'self-correct')">我答对了</button><button type="button" :disabled="saveStatus==='error' || saveStatus==='conflict'" @click="judge(q,'self-incorrect')">我答错了</button><span>也可暂不判断</span></div>
      </template></article>
      <button v-if="!sessionId && error" class="plain" :disabled="busy" @click="load">{{busy?'加载中…':'继续加载'}}</button><p v-else-if="busy">加载中…</p>
    </main>
    <footer v-if="current" class="practice-dock"><button type="button" class="secondary favorite" :disabled="favoriteBusy || !!favoriteError" :aria-pressed="favoriteIds.includes(current.id)" @click="toggleFavorite(current)"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="m12 3 2.7 5.5 6.1 .9-4.4 4.3 1 6.1-5.4-2.9-5.4 2.9 1-6.1-4.4-4.3 6.1-.9z"/></svg>{{favoriteIds.includes(current.id) ? '已收藏' : '收藏'}}</button><button type="button" class="secondary" :disabled="position===0" @click="jump(position-1)">上一题</button><button v-if="mode!=='背题模式' && !results[current.id]" type="button" class="secondary" :disabled="position+1>=items.length" @click="jump(position+1)">跳过</button><button v-if="mode!=='背题模式' && !results[current.id]" type="button" class="primary-action" :disabled="saveStatus==='error' || saveStatus==='conflict' || !responses[current.id]?.some(value=>value.trim())" @click="submit(current)">提交答案</button><button v-else type="button" class="primary-action" :disabled="position+1>=items.length" @click="jump(position+1)">下一题</button></footer>
    <Teleport to="body"><div v-if="sheetOpen" class="sheet-backdrop" @click.self="sheetOpen=false" @keydown.esc="sheetOpen=false"><section class="answer-sheet" role="dialog" aria-modal="true" aria-labelledby="sheet-title"><div class="handle"></div><div class="question-top"><h2 id="sheet-title" ref="sheetTitle" tabindex="-1">答题卡</h2><small v-if="mode!=='背题模式'">已提交 {{submittedCount}} / {{total}}</small><small v-else>只读 · {{total}} 题</small></div><div class="answer-grid"><button v-for="(question,i) in items" :key="question.id" type="button" class="tile" :class="{draft: responses[question.id]?.some(v=>v.trim()), done: !!results[question.id]}" :aria-current="position===i ? 'true' : undefined" :aria-label="`第 ${i+1} 题，${results[question.id] ? '已提交' : responses[question.id]?.some(v=>v.trim()) ? '已选未提交' : '未答'}`" @click="jump(i)">{{i+1}}</button></div><p class="legend">白色：未答　灰色：已选未提交　黑色：已提交</p><button class="sheet-close" type="button" @click="sheetOpen=false">关闭</button></section></div></Teleport>
    <div v-if="source" class="source"><button class="plain" @click="source=null">关闭来源</button><h2>原文位置</h2><p v-if="source.chapter">{{source.chapter}}</p><p v-for="(loc,i) in source.sources" :key="i">{{locationText(loc)}}</p><button class="plain" @click="source=null;openEvidence()">核对提取原文</button></div>
    <div v-if="showingEvidence" class="source"><button class="plain" @click="showingEvidence=false">关闭原文</button><p>包含未归属内容 · 共 {{evidence.length}} 段</p><p v-for="warning in evidenceWarnings" :key="warning">{{warning}}</p><div v-for="id in evidenceImages" :key="id"><button v-if="!pictures[id]" class="plain" @click="picture(id)">查看文档原图 / 页面</button><img v-else :src="pictures[id]" alt="文档原图或页面"></div><article v-for="(b,i) in visibleEvidence" :key="i"><small>{{locationText(b.location)}}</small><p>{{b.text}}</p></article><button class="plain" :disabled="evidenceOffset===0" @click="evidenceOffset=Math.max(0,evidenceOffset-30)">上一页</button><button class="plain" :disabled="evidenceOffset+30>=evidence.length" @click="evidenceOffset+=30">下一页</button></div>
  </section>
</template>
<style scoped>
.practice-screen{width:100%;min-height:0;flex:1;display:flex;flex-direction:column;color:#141517}.practice-header{display:flex;align-items:center;gap:8px;padding:4px 16px;min-height:56px}.practice-header h1{flex:1;font-size:18px;margin:0}.back{border:0;background:transparent;color:inherit;font-size:32px;min-width:32px;min-height:44px}.sheet-trigger{border:1px solid #d9dbe2;background:#fff;border-radius:999px;padding:0 18px;min-height:40px;color:#141517;font-weight:650}.progress{padding:4px 20px 10px}.progress>div:first-child,.question-top{display:flex;align-items:center;justify-content:space-between;gap:8px}.progress-track{height:5px;background:#dfe1e6;border-radius:5px;margin-top:9px;overflow:hidden}.progress-track i{display:block;height:100%;background:#171717;transition:width .2s ease}.question-scroll{min-height:0;overflow:auto;flex:1;padding:0 13px 14px}.save-hint{font-size:11px;color:#737780;margin:3px 2px 8px}.question-card{border-radius:18px;background:#fcfcfd;padding:13px 12px 17px;box-shadow:0 6px 18px #1010100a}.tag{background:#e7e8ec;border-radius:999px;padding:3px 10px;font-size:13px;font-weight:700}.plain{border:0;background:none;color:#45474d;min-height:40px}.stem{font-size:17px;line-height:1.65;white-space:pre-wrap;overflow-wrap:anywhere;margin:8px 0 15px}.options{display:grid;gap:8px}.option{width:100%;display:flex;align-items:center;gap:11px;text-align:left;min-height:45px;font-size:16px;line-height:1.55;padding:8px 11px;border:1px solid #d5d7df;border-radius:10px;background:#fff;color:#141517;transition:background-color .18s,border-color .18s}.option:disabled{opacity:1}.option.picked{background:#ecedf1;border-color:#bfc2cc}.option.correct-option{background:#e4f5e5;border-color:#bfe0c1}.option.incorrect-option{background:#fbe8e8;border-color:#edc6ca}.option-letter{min-width:24px;text-align:center;border-right:1px solid #d6d7df;padding-right:7px}.option-text{overflow-wrap:anywhere;white-space:pre-wrap}.result-strip{display:flex;justify-content:space-between;gap:8px;flex-wrap:wrap;font-size:14px;padding:8px 10px;background:#eeeff2;border-radius:9px;margin-top:12px}.explanation{margin-top:14px;border-top:1px solid #e5e6e9;padding-top:12px}.explanation h3,.explanation p{margin:4px 0}.issues{padding:10px;background:#f3eee4;border-radius:8px;font-size:13px;margin-bottom:10px}.issues p{margin:4px 0}.practice-screen img{max-width:100%;height:auto}.text-inputs{display:grid;gap:8px}.text-inputs textarea,.text-inputs input{font:inherit;font-size:16px;width:100%;min-height:44px;border:1px solid #d5d7df;border-radius:10px;padding:8px}.practice-dock{flex:none;display:flex;gap:8px;padding:10px 14px calc(10px + env(safe-area-inset-bottom))}.practice-dock button,.sheet-close{flex:1;min-height:44px;border:0;border-radius:999px;font-weight:700}.secondary{background:#fff;color:#171717}.practice-dock .favorite{flex:0 0 24%;display:flex;align-items:center;justify-content:center;gap:4px;font-size:13px}.favorite svg{width:18px;height:18px;fill:none;stroke:currentColor;stroke-width:1.8}.favorite[aria-pressed=true] svg{fill:currentColor}.primary-action,.sheet-close{background:#171717;color:#fff}.practice-dock button:disabled{opacity:1;background:#e1e3e7;color:#606269}.sheet-backdrop{position:fixed;inset:0;background:#13151a55;z-index:1000;display:flex;align-items:flex-end;justify-content:center;animation:fade-in .18s ease-out}.answer-sheet{width:min(100%,460px);max-height:85dvh;overflow:auto;background:#fafbfc;border-radius:24px 24px 0 0;padding:9px 17px calc(16px + env(safe-area-inset-bottom));animation:sheet-in .19s ease-out}.answer-sheet h2{margin:0}.handle{width:38px;height:4px;margin:0 auto 13px;border-radius:10px;background:#c9cad1}.answer-grid{display:grid;grid-template-columns:repeat(6,minmax(0,1fr));gap:8px;margin-top:14px}.tile{border-radius:8px;aspect-ratio:1;border:1px solid #bfc1c9;background:#fff;color:#171717;font-weight:700}.tile.draft{background:#d9dbe1}.tile.done{background:#242527;color:white;border-color:#242527}.tile[aria-current]{outline:2px solid #626773;outline-offset:2px}.legend{font-size:12px;text-align:center;margin:14px 0}.sheet-close{width:100%}.source{position:fixed;inset:8% 5%;background:white;z-index:1001;padding:20px;border:1px solid #ddd;border-radius:16px;overflow:auto;box-shadow:0 0 0 100vmax #0006}.self-judge{display:flex;gap:8px;align-items:center;flex-wrap:wrap}@keyframes fade-in{from{opacity:0}}@keyframes sheet-in{from{transform:translateY(22px);opacity:.65}}@media(prefers-reduced-motion:reduce){.sheet-backdrop,.answer-sheet{animation:none}.progress-track i,.option{transition:none}}
.blank-field{display:flex;align-items:center;min-width:0;border:1px solid #d5d7df;border-radius:10px;background:#fff;overflow:hidden}.blank-field:focus-within{border-color:#8e929c}.blank-field .blank-number{flex:none;min-width:38px;text-align:center;color:#777b85;font-size:14px;font-weight:600}.text-inputs .blank-field input{min-width:0;flex:1;border:0;border-radius:0;background:transparent;outline:0;padding:10px 12px}.blank-field input::placeholder{color:#9397a0}.practice-dock button{min-width:0;padding-inline:4px;white-space:nowrap;font-size:13px}
</style>
