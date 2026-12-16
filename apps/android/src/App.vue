<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import AccountView from './AccountView.vue'
import ImportView from './ImportView.vue'
import BankView from './BankView.vue'
import PracticeConfig from './PracticeConfig.vue'
import shuffleIcon from '../../android-preview/ui/assets/shuffle.png'

const bankView=ref<{closeOverlay:()=>boolean}|null>(null)
const selectedBank = ref<string | null>(null), selectedBankTitle = ref('题库练习'), modeOrigin = ref('题库')
const selectedMode=ref<'顺序练习'|'随机练习'|'章节练习'|'收藏练习'|'背题模式'>('顺序练习')
const modeCount=ref<number|null>(null), modeSubmitted=ref<number|null>(null), modeSummaryError=ref(false), modeCountError=ref(false)
const practiceScope=ref<PracticeScope|undefined>(), practiceOrder=ref<PracticeMode>('sequence')
function startScoped(scope:PracticeScope,mode:PracticeMode) { practiceScope.value=scope; practiceOrder.value=mode; page.value='题目' }
async function openBank(id:string) {
  const owner = session.value?.account.id
  const title = banks.value?.find(bank=>bank.id===id)?.title
  modeOrigin.value = page.value === '练习' ? '练习' : '题库'
  selectedMode.value='顺序练习'; practiceScope.value=undefined; selectedBank.value=id; selectedBankTitle.value=title ?? '题库练习'; page.value='练习方式'
  if (!title && owner) {
    try {
      const rows=await auth.banks()
      if (selectedBank.value===id && signedIn.value && session.value?.account.id===owner) selectedBankTitle.value=rows.find(bank=>bank.id===id)?.title ?? '题库练习'
    } catch { /* The questions request still provides its own retry/error state. */ }
  }
}
import { auth, message, type AuthError, type BankSummary, type BankDeletionImpact, type Session, type PracticeScope, type PracticeMode } from './auth'
import { invoke, isTauri, type PluginListener } from '@tauri-apps/api/core'
import { onBackButtonPress } from '@tauri-apps/api/app'
const page = ref('题库'), previousPage = ref('题库'), pendingTarget = ref('题库')
const loginVisible = ref(false), session = ref<Session | null>(null), verified = ref(false)
const notice = ref(''), busy = ref(false)
const transientNotice = computed(() => ['题库已删除','登录成功','已退出登录'].includes(notice.value))
let noticeTimer: ReturnType<typeof setTimeout> | undefined
function showSuccess(value:string) {
  clearTimeout(noticeTimer)
  notice.value=value
  noticeTimer=setTimeout(() => {notice.value=''},2500)
}
watch(notice, value => { if(!['题库已删除','登录成功','已退出登录'].includes(value))clearTimeout(noticeTimer) }, {flush:'sync'})
const tabs = ['题库', '练习', '错题', '我的']
const navPosition = ref<number | null>(null)
const navElement = ref<HTMLElement | null>(null)
let navPointer: {id:number; startX:number; startY:number; position:number; dragged:boolean} | null = null
let ignoreNavClickUntil = 0
const activeTab = computed(() => {
  if (page.value === '练习方式') return modeOrigin.value === '练习' ? 1 : 0
  if (page.value === '导入题目') return 0
  return Math.max(0, tabs.indexOf(page.value))
})
function navDown(event:PointerEvent) {
  if (!event.isPrimary || event.button !== 0 || !(event.target as HTMLElement).closest('button')) return
  navPointer={id:event.pointerId,startX:event.clientX,startY:event.clientY,position:activeTab.value,dragged:false}
}
function navMove(event:PointerEvent) {
  const pointer=navPointer, nav=navElement.value
  if (!pointer || !nav || pointer.id!==event.pointerId) return
  if (!pointer.dragged) {
    if (Math.abs(event.clientX-pointer.startX)<8 || Math.abs(event.clientX-pointer.startX)<Math.abs(event.clientY-pointer.startY)) return
    pointer.dragged=true; nav.setPointerCapture(pointer.id)
  }
  const first=nav.querySelector('button')?.getBoundingClientRect()
  if (!first) return
  pointer.position=Math.max(0,Math.min(tabs.length-1,(event.clientX-(first.left+first.width/2))/first.width))
  navPosition.value=pointer.position
}
function navEnd(event:PointerEvent, commit:boolean) {
  const pointer=navPointer
  if (!pointer || event.pointerId!==pointer.id) return
  navPointer=null; navPosition.value=null
  if (navElement.value?.hasPointerCapture(pointer.id)) navElement.value.releasePointerCapture(pointer.id)
  if (pointer.dragged) {
    ignoreNavClickUntil=performance.now()+450
    if (commit) navigate(tabs[Math.round(pointer.position)])
  }
}
function navClick(event:MouseEvent, tab:string) {
  if (event.detail!==0 && performance.now()<ignoreNavClickUntil) return
  navigate(tab)
}

const iconPaths: Record<string, string> = {
  题库:'M12 6C9 3.8 5 3.8 2.5 5v14c3-1.3 6.4-1.1 9.5 .8 3.1-1.9 6.5-2.1 9.5-.8V5C19 3.8 15 3.8 12 6Zm0 0v13.8',
  练习:'m4 16-1 5 5-1L20 8l-4-4zM14 6l4 4',
  错题:'M9 5H6a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7a2 2 0 0 0-2-2h-3 M9 4a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v3H9z M8.5 14l2.5 2.5 4.5-5',
  我的:'M16 8a4 4 0 1 1-8 0 4 4 0 0 1 8 0ZM4 21v-2a5 5 0 0 1 5-5h6a5 5 0 0 1 5 5v2z',
  章节:'m12 3 9 5-9 5-9-5 9-5Zm-9 10 9 5 9-5M3 18l9 5 9-5',
  顺序:'M8 6h12M8 12h12M8 18h12M4 6h.1M4 12h.1M4 18h.1',
  收藏:'m12 3 2.7 5.5 6.1 .9-4.4 4.3 1 6.1-5.4-2.9-5.4 2.9 1-6.1-4.4-4.3 6.1-.9z',
  搜索:'M16 10a6 6 0 1 1-12 0 6 6 0 0 1 12 0Zm-1.7 4.3L20 20',
}
const laterModes = [{name:'随机练习',image:shuffleIcon},{name:'章节练习',icon:'章节'},{name:'收藏练习',icon:'收藏'},{name:'背题模式',icon:'题库'},{name:'模拟考试',icon:'错题'}]
const signedIn = computed(() => session.value !== null && verified.value)
const libraryOwner = computed(() => signedIn.value ? session.value?.account.id : undefined)
const banks = ref<BankSummary[] | null>(null)
const bankError = ref('')
const bankQuery = ref('')
const deletingBank=ref<BankSummary|null>(null), deletionImpact=ref<BankDeletionImpact|null>(null), deletionBusy=ref(false), deletionError=ref('')
async function requestDeletion(bank:BankSummary) {
  if(deletionBusy.value)return
  deletingBank.value=bank;deletionImpact.value=null;deletionError.value='';deletionBusy.value=true
  const owner=libraryOwner.value
  try {const impact=await auth.bankDeletionImpact(bank.id);if(deletingBank.value?.id===bank.id && libraryOwner.value===owner)deletionImpact.value=impact}
  catch(e){if(deletingBank.value?.id===bank.id)deletionError.value=message(e)}
  finally {deletionBusy.value=false}
}
async function confirmDeletion() {
  const bank=deletingBank.value, owner=libraryOwner.value
  if(!bank || !deletionImpact.value || deletionBusy.value || !owner)return
  deletionBusy.value=true;deletionError.value=''
  try {await auth.bankDelete(bank.id);if(libraryOwner.value===owner){banks.value=banks.value?.filter(item=>item.id!==bank.id) ?? null;deletingBank.value=null;showSuccess('题库已删除')}}
  catch(e){deletionError.value=message(e)} finally {deletionBusy.value=false}
}
function cancelDeletion() { if(!deletionBusy.value){deletingBank.value=null;deletionError.value=''} }
const visibleBanks = computed(() => banks.value?.filter(bank =>
  bank.title.toLowerCase().includes(bankQuery.value.trim().toLowerCase())))

// Cache only within this account/bank visit; revalidate when returning to the page.
const modeProgress = new Map<string,number>()
watch([libraryOwner,page,selectedBank], async ([owner,currentPage,bank], _, onCleanup) => {
  modeCount.value=null;modeCountError.value=false;modeProgress.clear()
  if(!owner || currentPage!=='练习方式' || !bank)return
  let active=true;onCleanup(()=>{active=false})
  try { const first=await auth.questions(bank,0);if(active)modeCount.value=first.total }
  catch {if(active)modeCountError.value=true}
}, {flush:'sync'})
watch([libraryOwner,page,selectedBank,selectedMode], async ([owner,currentPage,bank,mode], _, onCleanup) => {
  modeSummaryError.value=false
  const key=mode==='随机练习' ? 'random' : 'sequence'
  modeSubmitted.value=modeProgress.get(key) ?? null
  if(!owner || currentPage!=='练习方式' || !bank || !['顺序练习','随机练习'].includes(mode))return
  let active=true;onCleanup(()=>{active=false})
  try {
    const saved=await auth.practiceLatest(bank,key)
    if(active){modeProgress.set(key,saved.progress.submitted.length);modeSubmitted.value=saved.progress.submitted.length}
  } catch(e) {
    if(!active)return
    if((e as {code?:string}).code==='NOT_FOUND'){modeProgress.set(key,0);modeSubmitted.value=0}
    else modeSummaryError.value=true
  }
}, {flush:'sync'})

watch([libraryOwner, page], async ([owner, currentPage], _, onCleanup) => {
  banks.value = null
  bankError.value = ''
  bankQuery.value = ''
  if (!owner || !['题库', '练习'].includes(currentPage)) return
  let active = true
  onCleanup(() => { active = false })
  try {
    const rows = await auth.banks()
    if (active && libraryOwner.value === owner) banks.value = rows
  } catch (failure) {
    if (active && libraryOwner.value === owner) bankError.value = message(failure)
  }
}, { flush: 'sync' })
let epoch = 0
let navigationGeneration = 0
let restoreUncertain = false
let timer: ReturnType<typeof setInterval>
let restoring: Promise<void> | null = null
let backListener: PluginListener | undefined
async function restore(showError = false) {
  const generation = epoch
  try {
    const current = await auth.restore()
    if (generation === epoch) { session.value = current; verified.value = true; restoreUncertain = false }
  } catch (failure) {
    if (generation !== epoch) return
    verified.value = false
    restoreUncertain = (failure as AuthError)?.code === 'UNAVAILABLE'
    if ((failure as AuthError)?.code === 'UNAUTHORIZED') {
      const expired = session.value !== null
      session.value = null
      if (expired || showError) notice.value = message(failure)
    } else if (showError) { notice.value = message(failure) }
  }
}
async function requireAccount(target: string) {
  if (busy.value) return
  const navigation = ++navigationGeneration
  notice.value = ''
  if (restoring) await restoring
  if (navigation !== navigationGeneration) return
  if (session.value || restoreUncertain) {
    await restore(true)
    if (navigation !== navigationGeneration) return
    if (signedIn.value) { page.value = target; return }
    if (session.value || restoreUncertain) return
  }
  pendingTarget.value = target; previousPage.value = page.value; loginVisible.value = true
}
function navigate(target: string) {
  if (target === '题库') { navigationGeneration++; page.value = target; notice.value = '' }
  else void requireAccount(target)
}
function authenticated(current: Session) {
  epoch++; session.value = current; verified.value = true; busy.value = false
  page.value = pendingTarget.value; loginVisible.value = false; showSuccess('登录成功')
}
function cancel() { navigationGeneration++; loginVisible.value = false; page.value = previousPage.value; notice.value = '' }
async function logout() {
  if (busy.value) return
  busy.value = true; notice.value = ''
  try { await auth.logout(); epoch++; session.value = null; verified.value = false; page.value = '题库'; showSuccess('已退出登录') }
  catch (failure) { notice.value = message(failure) }
  finally { busy.value = false }
}
function foreground() { if (!busy.value && document.visibilityState === 'visible' && session.value) void restore(true) }
onMounted(() => {
  restoring = restore().finally(() => { restoring = null })
  document.addEventListener('visibilitychange', foreground); window.addEventListener('focus', foreground)
  timer = setInterval(foreground, 30000)
  if (isTauri()) void onBackButtonPress(({ canGoBack }) => {
    if (busy.value) return
    if (deletingBank.value) cancelDeletion()
    else if (loginVisible.value) cancel()
    else if (page.value === '题目') { if (!bankView.value?.closeOverlay()) page.value=['章节练习','收藏练习'].includes(selectedMode.value) ? '练习设置' : '练习方式' }
    else if (page.value === '练习设置') page.value='练习方式'
    else if (page.value === '练习方式') navigate(modeOrigin.value)
    else if (page.value !== '题库') page.value = '题库'
    else if (canGoBack) history.back()
    else void invoke('auth_exit').catch(() => {})
  }).then(listener => { backListener = listener }).catch(() => {})
})
onUnmounted(() => { clearInterval(timer); clearTimeout(noticeTimer); document.removeEventListener('visibilitychange', foreground); window.removeEventListener('focus', foreground); void backListener?.unregister() })
</script>
<template>
  <div class="shell" :data-page="page">
    <AccountView v-if="loginVisible" @cancel="cancel" @success="authenticated" @busy="busy = $event" />
    <template v-else>
      <header v-if="page !== '题目' && page !== '练习设置'"><button v-if="(page === '导入题目' || page === '题目' || page === '练习方式')" class="import-back" type="button" aria-label="返回题库" @click="navigate(page === '练习方式' ? modeOrigin : '题库')"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M14 5 7 12l7 7M7 12h12"/></svg></button><h1 v-if="page !== '练习方式'">{{ page }}</h1><button v-if="page !== '导入题目' && page !== '练习方式'" class="account-entry" type="button" @click="requireAccount('我的')">{{ signedIn ? session?.account.username : '登录 / 注册' }}</button></header>
      <main :class="{ 'practice-main': page === '题目' || page === '练习设置' }">
        <template v-if="page === '题库'">
          <label class="search"><svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path :d="iconPaths['搜索']"/></svg><input v-model="bankQuery" type="search" aria-label="搜索题库" placeholder="搜索题库"></label>
          <div class="count-strip"><b>我的题库<span v-if="signedIn && banks"> · {{ banks.length }} 个</span></b><button class="light-button" type="button" @click="requireAccount('导入题目')">导入</button></div>
          <p v-if="signedIn && bankError" class="feedback" role="status">{{ bankError }}</p>
          <p v-else-if="signedIn && !banks" class="feedback" role="status">正在加载题库…</p>
          <ul v-else-if="signedIn && visibleBanks?.length" class="bank-list" aria-label="我的题库"><li v-for="bank in visibleBanks" :key="bank.id" class="bank-row"><button class="bank-entry" type="button" @click="openBank(bank.id)"><svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path :d="iconPaths['题库']"/></svg><b>{{ bank.title }}</b><svg class="entry-arrow" viewBox="0 0 24 24" aria-hidden="true"><path d="m9 6 6 6-6 6"/></svg></button><button class="bank-delete" type="button" :aria-label="`删除题库 ${bank.title}`" @click="requestDeletion(bank)">删除</button></li></ul>
          <p v-else-if="signedIn && banks?.length" class="feedback" role="status">没有匹配的题库。</p>
          <section v-else class="empty"><svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path :d="iconPaths['题库']"/></svg><h2>暂无题库</h2><p>导入文档后即可开始练习。</p><button class="primary empty-button" type="button" @click="requireAccount('导入题目')">导入文档</button></section>
        </template>
        <section v-else-if="page === '练习' && signedIn" class="practice-home">
          <div class="resume"><h2>继续练习</h2><p>选择题库后，将读取服务器上最近保存的进度。</p></div>
          <h2 class="section-title">选择题库</h2>
          <p v-if="bankError" role="alert">{{bankError}} <button type="button" @click="page='题库'">返回题库</button></p>
          <p v-else-if="!banks" role="status">正在加载题库…</p>
          <div v-else-if="banks.length" class="practice-list"><button v-for="bank in banks" :key="bank.id" class="practice-bank" type="button" @click="openBank(bank.id)"><svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path :d="iconPaths['题库']"/></svg><b>{{bank.title}}</b><svg class="entry-arrow" viewBox="0 0 24 24" aria-hidden="true"><path d="m9 6 6 6-6 6"/></svg></button></div>
          <section v-else class="empty"><h2>暂无题库</h2><p>导入文档后即可开始练习。</p><button class="primary empty-button" type="button" @click="requireAccount('导入题目')">导入文档</button></section>
        </section>
        <ImportView v-else-if="page === '导入题目' && session" :key="session.account.id" @open-bank="openBank" />
        <section v-else-if="page === '练习方式' && selectedBank && signedIn" class="mode-page"><p>选择练习方式</p><h2>{{selectedBankTitle}}</h2><div class="mode-summary"><strong>{{modeCount===null ? (modeCountError ? '题量暂不可用' : '题量待加载') : `${modeCount} 题`}} · {{modeSummaryError ? '进度暂不可用' : ['章节练习','收藏练习'].includes(selectedMode) ? '选择练习范围' : modeSubmitted===null ? '读取进度中' : `已提交 ${modeSubmitted} 题`}}</strong></div><div class="mode-grid"><button class="mode" :class="{selected:selectedMode==='顺序练习'}" type="button" :aria-pressed="selectedMode==='顺序练习'" @click="selectedMode='顺序练习'"><svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path :d="iconPaths['顺序']"/></svg><b>顺序练习</b></button><button v-for="mode in laterModes" :key="mode.name" class="mode" :class="{selected:selectedMode===mode.name}" type="button" :disabled="!['随机练习','章节练习','收藏练习','背题模式'].includes(mode.name)" :aria-pressed="['随机练习','章节练习','收藏练习','背题模式'].includes(mode.name) ? selectedMode===mode.name : undefined" @click="mode.name==='随机练习' ? selectedMode='随机练习' : mode.name==='章节练习' ? selectedMode='章节练习' : mode.name==='收藏练习' ? selectedMode='收藏练习' : mode.name==='背题模式' ? selectedMode='背题模式' : null"><img v-if="mode.image" class="icon" :src="mode.image" alt=""><svg v-else class="icon" viewBox="0 0 24 24" aria-hidden="true"><path :d="iconPaths[mode.icon!]"/></svg><b>{{mode.name}}</b><small v-if="!['随机练习','章节练习','收藏练习','背题模式'].includes(mode.name)">后续开放</small></button></div><button class="primary" type="button" @click="page=['章节练习','收藏练习'].includes(selectedMode) ? '练习设置' : '题目'">开始练习</button></section>
        <PracticeConfig v-else-if="page === '练习设置' && selectedBank && signedIn" :bank-id="selectedBank" :bank-title="selectedBankTitle" :initial-scope="practiceScope" :initial-mode="practiceOrder" :favorites-only="selectedMode==='收藏练习'" @back="page='练习方式'" @start="startScoped" />
        <BankView v-else-if="page === '题目' && selectedBank && signedIn" ref="bankView" :key="session!.account.id + selectedBank" :bank-id="selectedBank" :bank-title="selectedBankTitle" :mode="selectedMode" :scope="['章节练习','收藏练习'].includes(selectedMode) ? practiceScope : undefined" :order="practiceOrder" @back="page=['章节练习','收藏练习'].includes(selectedMode) ? '练习设置' : '练习方式'" />
        <section v-else-if="!signedIn" class="empty"><h2>请重新登录</h2><button class="primary" type="button" @click="requireAccount(page)">登录</button></section>
        <section v-else-if="page === '错题'" class="wrong-home"><label class="search"><svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path :d="iconPaths['搜索']"/></svg><input type="search" aria-label="搜索错题" placeholder="搜索错题" disabled></label><div class="segments"><button type="button" disabled>全部</button><button type="button" disabled>待巩固</button><button type="button" disabled>接近掌握</button></div><section class="empty"><svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path :d="iconPaths['错题']"/></svg><h2>错题功能尚未开放</h2><p>错题记录与重练将在后续版本接入。</p></section></section>
        <section v-else-if="page === '我的'" class="profile-home"><div class="profile-account"><svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path :d="iconPaths['我的']"/></svg><div><b>个人学习空间</b><small>{{session?.account.username}} · 已登录</small></div></div><div class="profile-stats"><h2>学习统计</h2><p>练习统计将在后续版本开放。</p></div><h2 class="section-title">学习记录</h2><div class="profile-panel"><button disabled>练习记录 <small>后续开放</small></button><button disabled>模考记录 <small>后续开放</small></button></div><h2 class="section-title">学习设置</h2><div class="profile-panel"><button disabled>错题设置 <small>后续开放</small></button></div><h2 class="section-title">数据与连接</h2><div class="profile-panel"><button disabled>服务状态 <small>后续开放</small></button><button disabled>备份与恢复 <small>后续开放</small></button></div><h2 class="section-title">应用</h2><div class="profile-panel"><button disabled>关于与更新 <small>后续开放</small></button><button type="button" :disabled="busy" @click="logout">{{busy ? '请稍候…' : '退出登录'}} <span>›</span></button></div></section>
        <section v-else class="empty"><h2>功能准备中</h2><p>{{ page === '导入题目' ? '导入功能将在后续版本开放。' : '题库与练习功能将在后续版本开放。' }}</p></section>
        <output v-if="notice" :class="transientNotice ? 'success-toast' : 'feedback'" role="status">{{ notice }}</output>
      </main>
      <div v-if="deletingBank" class="delete-backdrop" @click.self="cancelDeletion">
        <div class="delete-dialog" role="dialog" aria-modal="true" aria-labelledby="delete-bank-title">
          <h2 id="delete-bank-title">删除题库？</h2>
          <p v-if="deletionBusy && !deletionImpact">正在读取题库影响…</p>
          <template v-if="deletionImpact"><p>“{{deletionImpact.title}}” · {{deletionImpact.questions}} 题 · {{deletionImpact.favorites}} 条收藏 · {{deletionImpact.sessions}} 个练习会话。</p><p>删除后题库将从列表移除，已有练习不能继续作答。原文件和历史快照会保留。</p></template>
          <p v-if="deletionError" role="alert">{{deletionError}} <button v-if="!deletionImpact" type="button" @click="requestDeletion(deletingBank)">重试</button></p>
          <div class="delete-actions"><button type="button" :disabled="deletionBusy" @click="cancelDeletion">取消</button><button type="button" :disabled="deletionBusy || !deletionImpact" @click="confirmDeletion">{{deletionBusy && deletionImpact ? '删除中…' : '确认删除'}}</button></div>
        </div>
      </div>
      <nav v-if="page !== '题目' && page !== '练习设置' && page !== '练习方式'" ref="navElement" aria-label="主导航" :data-dragging="navPosition !== null ? '' : undefined" @pointerdown="navDown" @pointermove="navMove" @pointerup="navEnd($event,true)" @pointercancel="navEnd($event,false)" @lostpointercapture="navEnd($event,false)"><span class="nav-glass" :style="{ transform: `translateX(${(navPosition ?? activeTab) * 100}%)` }" aria-hidden="true"></span><button v-for="tab in tabs" :key="tab" type="button" :aria-current="page === tab || (page === '导入题目' && tab === '题库') || (page === '练习方式' && tab === modeOrigin) ? 'page' : undefined" @click="navClick($event,tab)"><span><svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path :d="iconPaths[tab]"/></svg><b>{{ tab }}</b></span></button></nav>
    </template>
  </div>
</template>

<style scoped>
.bank-row{display:flex;align-items:stretch;gap:7px;margin-bottom:8px}.bank-row .bank-entry{margin:0;flex:1;min-width:0}.bank-delete{min-width:52px;border:1px solid #dfe1e6;border-radius:14px;background:#fafbfc;color:#a43d3d;font:inherit}.delete-backdrop{position:fixed;z-index:20;inset:0;padding:24px;display:grid;place-items:center;background:#0007}.delete-dialog{width:min(100%,330px);padding:22px;border-radius:20px;background:#fafbfc}.delete-dialog h2{font-size:19px}.delete-dialog p{font-size:14px;line-height:1.6;color:#555965;overflow-wrap:anywhere}.delete-actions{display:flex;justify-content:flex-end;gap:10px}.delete-actions button{min-height:44px;border:0;padding:0 15px;border-radius:99px}.delete-actions button:last-child{background:#171717;color:white}.delete-actions button:disabled{opacity:.5}
.bank-entry,.practice-bank{width:100%;display:flex;align-items:center;gap:14px;padding:10px 14px;border:1px solid #dfe1e6;background:#fafbfc;border-radius:14px;text-align:left;min-height:48px;font:inherit;margin-bottom:8px;color:#141517;transition:background-color .13s ease}.bank-entry b,.practice-bank b{flex:1;min-width:0;overflow-wrap:anywhere}.bank-entry:active,.practice-bank:active{background:#eceef2}.resume{background:rgba(255,255,255,.65);border:1px solid #e1e3e994;border-radius:16px;padding:16px}.resume h2{margin:0 0 6px}.resume p{color:#575960;margin:0;font-size:14px}.section-title{margin:18px 3px 9px}.practice-list{padding:4px;background:rgba(255,255,255,.65);border:1px solid #e1e3e994;border-radius:16px}.practice-bank{border:0;border-radius:8px;background:transparent;margin:0}.practice-bank+.practice-bank{border-top:1px solid #dfe1e6}.wrong-home .search{background:#e6e8ed;box-shadow:none}.segments{display:grid;grid-template-columns:repeat(3,1fr);gap:7px;margin:12px 0 14px}.segments button{border:0;border-radius:999px;min-height:37px;background:#fafbfc}.profile-account,.profile-stats,.profile-panel{background:rgba(255,255,255,.65);border:1px solid #e1e3e994;border-radius:16px;padding:14px;box-shadow:0 4px 12px #191f2f10}.profile-account{display:flex;align-items:center;gap:14px}.profile-account>.icon{width:41px;height:41px;border-radius:10px;background:#eceef2;padding:8px}.profile-account small{display:block;margin-top:3px}.profile-stats{margin-top:12px}.profile-stats h2{margin:0 0 8px}.profile-stats p{margin:0;color:#575960;font-size:14px}.profile-panel{padding:0 14px}.profile-panel button{width:100%;display:flex;justify-content:space-between;align-items:center;text-align:left;border:0;background:none;min-height:48px;color:#141517}.profile-panel button+button{border-top:1px solid #dfe1e6}.profile-panel button:disabled{opacity:.55}.mode-page>p{color:#141517;font-size:17px;font-weight:700;margin:15px 4px 7px}.mode-page h2{font-size:24px;overflow-wrap:anywhere}.mode-summary{min-height:56px;line-height:24px;font-variant-numeric:tabular-nums;border-radius:14px;background:#fff;padding:16px;margin:12px 0}.mode-grid{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:10px;margin:19px 0 20px}.mode{position:relative;min-height:80px;justify-content:center;border:1px solid transparent;border-radius:15px;background:#fafbfc;color:#171717;display:flex;align-items:center;gap:10px;padding:15px;text-align:left}.mode.selected{border-color:#171717}.mode:disabled{opacity:.55}.mode .icon{width:30px;height:30px;object-fit:contain}.mode small{position:absolute;right:9px;bottom:5px;font-size:10px;white-space:nowrap}.practice-main{padding:0;overflow:hidden;display:flex;flex-direction:column}
nav{touch-action:pan-y pinch-zoom;user-select:none;-webkit-user-select:none}nav[data-dragging] .nav-glass{transition:none}@media(prefers-reduced-motion:reduce){.bank-entry,.practice-bank,.nav-glass{transition:none}}ul[aria-label="我的题库"]{list-style:none;padding:0;margin:0}
.entry-arrow{width:22px;height:22px;margin-left:auto;flex:none;fill:none;stroke:#171717;stroke-width:1.9;stroke-linecap:round;stroke-linejoin:round}
.success-toast{position:absolute;z-index:9;bottom:calc(78px + env(safe-area-inset-bottom));left:50%;transform:translateX(-50%);max-width:calc(100% - 32px);padding:10px 18px;border-radius:12px;background:#202123;color:#fff;text-align:center;font-size:14px;pointer-events:none;box-shadow:0 4px 14px #0002}
</style>
