<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { auth, message, type OriginalQuestion, type PracticeMode, type PracticeScope } from './auth'
const props=defineProps<{bankId:string;bankTitle:string;initialScope?:PracticeScope;initialMode?:PracticeMode;favoritesOnly?:boolean}>()
const emit=defineEmits<{back:[];start:[scope:PracticeScope,mode:PracticeMode]}>()
const questions=ref<OriginalQuestion[]>([]), loading=ref(false), error=ref('')
const selectedChapters=ref<string[]>([]),selectedTypes=ref<string[]>([]),order=ref<PracticeMode>('sequence'),count=ref(1)
const labels:Record<string,string>={single_choice:'单选题',multi_choice:'多选题',true_false:'判断题',fill_blank:'填空题',short_answer:'简答题'}
const chapters=computed(()=>[...new Set(questions.value.map(q=>q.chapter ?? ''))])
const types=computed(()=>Object.keys(labels).filter(t=>questions.value.some(q=>q.type===t)))
const available=computed(()=>questions.value.filter(q=>selectedChapters.value.includes(q.chapter ?? '') && selectedTypes.value.includes(q.type)).length)
const countError=computed(()=>!Number.isInteger(count.value) || count.value<1 ? '请输入大于 0 的题量。' : count.value>available.value ? `当前范围只有 ${available.value} 道题，请调整范围或题量。` : '')
async function load() {
  if(loading.value)return
  loading.value=true;error.value=''
  try {
    const rows:OriginalQuestion[]=[];let total=0
    do {const page=await auth.questions(props.bankId,rows.length); total=page.total;if(!page.items.length && rows.length<total) throw new Error('题目加载未完成');rows.push(...page.items)} while(rows.length<total)
    if (props.favoritesOnly) {const ids=new Set((await auth.favorites(props.bankId)).items);questions.value=rows.filter(q=>ids.has(q.id))} else questions.value=rows
    const availableRows=questions.value;selectedChapters.value=props.initialScope ? [...props.initialScope.chapters] : [...chapters.value];selectedTypes.value=props.initialScope ? [...props.initialScope.types] : [...types.value];count.value=props.initialScope?.count ?? (availableRows.length || 1);order.value=props.initialMode ?? 'sequence'
  } catch(e){error.value=message(e)} finally{loading.value=false}
}
function start() {
  if(!selectedChapters.value.length || !selectedTypes.value.length || countError.value)return
  emit('start',{chapters:[...selectedChapters.value],types:[...selectedTypes.value],count:count.value,...(props.favoritesOnly ? {favorites_only:true} : {})},order.value)
}
onMounted(load)
</script>
<template>
  <section class="practice-config">
    <header class="config-header"><button type="button" aria-label="返回练习方式" @click="emit('back')">‹</button><h1>练习设置</h1></header>
    <main class="config-scroll"><div class="panel bank"><b>{{bankTitle}}</b><small>题库</small></div>
      <p v-if="loading" role="status">正在加载题库…</p><p v-if="error" role="alert">{{error}} <button type="button" @click="load">重试</button></p>
      <template v-if="!loading && !error">
        <section class="panel"><h2>章节</h2><small>选择本次练习包含的章节，可多选</small><div class="chapters"><label v-for="chapter in chapters" :key="chapter"><input v-model="selectedChapters" type="checkbox" :value="chapter">{{chapter || '未分类'}}</label></div><p v-if="!chapters.length">{{favoritesOnly ? '暂无收藏，先在题目页收藏后再练习。' : '题库中没有可练习的题目。'}}</p></section>
        <section class="panel"><h2>出题顺序</h2><small>设置本次练习的出题顺序</small><div class="chips"><label v-for="item in [{value:'sequence',label:'顺序'},{value:'random',label:'随机'}]" :key="item.value"><input v-model="order" type="radio" :value="item.value" name="order">{{item.label}}</label></div></section>
        <section class="panel"><h2>题型</h2><small>选择本次练习包含的题型，可多选</small><div class="chips"><label v-for="type in types" :key="type"><input v-model="selectedTypes" type="checkbox" :value="type">{{labels[type]}}</label></div></section>
        <section class="panel"><label class="count">练习题量<input v-model.number="count" type="number" min="1" max="2000" inputmode="numeric"></label><small>当前范围 {{available}} 题</small><p v-if="countError" class="error" role="alert">{{countError}}</p></section>
      </template>
    </main><footer><button type="button" :disabled="loading || !!error || !selectedChapters.length || !selectedTypes.length || !!countError" @click="start">开始练习</button></footer>
  </section>
</template>
<style scoped>
.practice-config{width:100%;min-height:0;flex:1;display:flex;flex-direction:column}.config-header{display:flex;align-items:center;gap:8px;padding:4px 16px;min-height:56px}.config-header button{border:0;background:transparent;font-size:32px;min-width:32px;min-height:44px;color:inherit}.config-header h1{margin:0;font-size:18px}.config-scroll{flex:1;min-height:0;overflow:auto;padding:8px 16px 18px;display:grid;align-content:start;gap:11px}.panel{background:rgba(255,255,255,.65);border:1px solid #e1e3e994;border-radius:16px;padding:14px;box-shadow:0 4px 12px #191f2f10}.panel h2{font-size:17px;margin:0}.panel small{color:#575960;font-size:13px}.bank small{display:block;margin-top:3px}.chapters{display:grid;margin-top:8px}.chapters label{display:flex;align-items:center;gap:10px;min-height:43px;border-top:1px solid #dfe1e6;overflow-wrap:anywhere}.chapters input,.chips input{accent-color:#18191a}.chips{display:flex;flex-wrap:wrap;gap:6px;margin-top:8px}.chips label{display:flex;align-items:center;gap:5px;min-height:34px;border:1px solid #dfe1e6;border-radius:999px;background:#f1f2f5;padding:5px 10px;font-size:13px}.chips label:has(input:checked){background:#202123;color:white}.count{display:grid;gap:5px;font-weight:650}.count input{width:100%;min-height:43px;font:inherit;font-size:16px;border:1px solid #dfe1e6;border-radius:10px;padding:9px 11px}.error{color:#a8272e;font-size:13px}.practice-config footer{padding:10px 14px calc(10px + env(safe-area-inset-bottom))}.practice-config footer button{width:100%;border:0;border-radius:999px;min-height:44px;color:#fff;background:#18191a;font-weight:700}.practice-config footer button:disabled{background:#e1e3e7;color:#606269;opacity:1}
</style>
