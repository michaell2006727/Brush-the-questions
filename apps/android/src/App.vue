<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import AccountView from './AccountView.vue'
import ImportView from './ImportView.vue'
import BankView from './BankView.vue'
const selectedBank = ref<string | null>(null), selectedBankTitle = ref('题库练习')
function openBank(id:string) { selectedBankTitle.value=banks.value?.find(bank=>bank.id===id)?.title ?? '题库练习'; selectedBank.value=id; page.value='练习方式' }
import { auth, message, type AuthError, type BankSummary, type Session } from './auth'
import { invoke, isTauri, type PluginListener } from '@tauri-apps/api/core'
import { onBackButtonPress } from '@tauri-apps/api/app'
const page = ref('题库'), previousPage = ref('题库'), pendingTarget = ref('题库')
const loginVisible = ref(false), session = ref<Session | null>(null), verified = ref(false)
const notice = ref(''), busy = ref(false)
const tabs = ['题库', '练习', '错题', '我的']
const iconPaths: Record<string, string> = {
  题库:'M12 6C9 3.8 5 3.8 2.5 5v14c3-1.3 6.4-1.1 9.5 .8 3.1-1.9 6.5-2.1 9.5-.8V5C19 3.8 15 3.8 12 6Zm0 0v13.8',
  练习:'m4 16-1 5 5-1L20 8l-4-4zM14 6l4 4',
  错题:'M9 5H6a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7a2 2 0 0 0-2-2h-3 M9 4a1 1 0 0 1 1-1h4a1 1 0 0 1 1 1v3H9z M8.5 14l2.5 2.5 4.5-5',
  我的:'M16 8a4 4 0 1 1-8 0 4 4 0 0 1 8 0ZM4 21v-2a5 5 0 0 1 5-5h6a5 5 0 0 1 5 5v2z',
  搜索:'M16 10a6 6 0 1 1-12 0 6 6 0 0 1 12 0Zm-1.7 4.3L20 20',
}
const signedIn = computed(() => session.value !== null && verified.value)
const libraryOwner = computed(() => signedIn.value ? session.value?.account.id : undefined)
const banks = ref<BankSummary[] | null>(null)
const bankError = ref('')
const bankQuery = ref('')
const visibleBanks = computed(() => banks.value?.filter(bank =>
  bank.title.toLowerCase().includes(bankQuery.value.trim().toLowerCase())))

watch([libraryOwner, page], async ([owner, currentPage], _, onCleanup) => {
  banks.value = null
  bankError.value = ''
  bankQuery.value = ''
  if (!owner || currentPage !== '题库') return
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
  page.value = pendingTarget.value; loginVisible.value = false; notice.value = '登录成功'
}
function cancel() { navigationGeneration++; loginVisible.value = false; page.value = previousPage.value; notice.value = '' }
async function logout() {
  if (busy.value) return
  busy.value = true; notice.value = ''
  try { await auth.logout(); epoch++; session.value = null; verified.value = false; page.value = '题库'; notice.value = '已退出登录' }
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
    if (loginVisible.value) cancel()
    else if (page.value !== '题库') page.value = '题库'
    else if (canGoBack) history.back()
    else void invoke('auth_exit').catch(() => {})
  }).then(listener => { backListener = listener }).catch(() => {})
})
onUnmounted(() => { clearInterval(timer); document.removeEventListener('visibilitychange', foreground); window.removeEventListener('focus', foreground); void backListener?.unregister() })
</script>
<template>
  <div class="shell" :data-page="page">
    <AccountView v-if="loginVisible" @cancel="cancel" @success="authenticated" @busy="busy = $event" />
    <template v-else>
      <header v-if="page !== '题目'"><button v-if="(page === '导入题目' || page === '题目' || page === '练习方式')" class="import-back" type="button" aria-label="返回题库" @click="navigate('题库')"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M14 5 7 12l7 7M7 12h12"/></svg></button><h1>{{ page }}</h1><button v-if="page !== '导入题目'" class="account-entry" type="button" @click="requireAccount('我的')">{{ signedIn ? session?.account.username : '登录 / 注册' }}</button></header>
      <main :class="{ 'practice-main': page === '题目' }">
        <template v-if="page === '题库'">
          <label class="search"><svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path :d="iconPaths['搜索']"/></svg><input v-model="bankQuery" type="search" aria-label="搜索题库" placeholder="搜索题库"></label>
          <div class="count-strip"><b>我的题库<span v-if="signedIn && banks"> · {{ banks.length }} 个</span></b><button class="light-button" type="button" @click="requireAccount('导入题目')">导入</button></div>
          <p v-if="signedIn && bankError" class="feedback" role="status">{{ bankError }}</p>
          <p v-else-if="signedIn && !banks" class="feedback" role="status">正在加载题库…</p>
          <ul v-else-if="signedIn && visibleBanks?.length" aria-label="我的题库"><li v-for="bank in visibleBanks" :key="bank.id"><button class="bank-entry" type="button" @click="openBank(bank.id)">{{ bank.title }} <span>查看题目 ›</span></button></li></ul>
          <p v-else-if="signedIn && banks?.length" class="feedback" role="status">没有匹配的题库。</p>
          <section v-else class="empty"><svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path :d="iconPaths['题库']"/></svg><h2>暂无题库</h2><p>导入文档后即可开始练习。</p><button class="primary empty-button" type="button" @click="requireAccount('导入题目')">导入文档</button></section>
        </template>
        <ImportView v-else-if="page === '导入题目' && session" :key="session.account.id" @open-bank="openBank" />
        <section v-else-if="page === '练习方式' && selectedBank && signedIn" class="mode-page"><p>选择练习方式</p><h2>{{selectedBankTitle}}</h2><div class="mode-summary">顺序练习</div><div class="mode-grid"><button class="mode selected" type="button" aria-pressed="true">☰ <b>顺序练习</b></button><button v-for="mode in ['随机练习','章节练习','收藏练习','背题模式','模拟考试']" :key="mode" class="mode" type="button" disabled><span>◇</span><b>{{mode}}</b><small>后续开放</small></button></div><button class="primary" type="button" @click="page='题目'">开始练习</button></section>
        <BankView v-else-if="page === '题目' && selectedBank && signedIn" :key="session!.account.id + selectedBank" :bank-id="selectedBank" :bank-title="selectedBankTitle" @back="page='练习方式'" />
        <section v-else-if="!signedIn" class="empty"><h2>请重新登录</h2><button class="primary" type="button" @click="requireAccount(page)">登录</button></section>
        <section v-else-if="page === '我的'" class="empty"><h2>{{ session?.account.username }}</h2><p>已登录</p><button class="primary" type="button" :disabled="busy" @click="logout">{{ busy ? '请稍候…' : '退出登录' }}</button></section>
        <section v-else class="empty"><h2>功能准备中</h2><p>{{ page === '导入题目' ? '导入功能将在后续版本开放。' : '题库与练习功能将在后续版本开放。' }}</p></section>
        <output v-if="notice" class="feedback" role="status">{{ notice }}</output>
      </main>
      <nav v-if="page !== '题目'" aria-label="主导航"><span class="nav-glass" :style="{ transform: `translateX(${Math.max(0, tabs.indexOf(page)) * 100}%)` }" aria-hidden="true"></span><button v-for="tab in tabs" :key="tab" type="button" :aria-current="page === tab || (tab === '题库' && page === '导入题目') ? 'page' : undefined" @click="navigate(tab)"><span><svg class="icon" viewBox="0 0 24 24" aria-hidden="true"><path :d="iconPaths[tab]"/></svg><b>{{ tab }}</b></span></button></nav>
    </template>
  </div>
</template>

<style scoped>.bank-entry{width:100%;padding:18px 14px;border:0;background:#fafbfc;border-radius:14px;text-align:left;min-height:56px;font:inherit;margin-bottom:10px;overflow-wrap:anywhere}.bank-entry span{display:block;font-size:12px;color:#737780;margin-top:5px}.mode-page>p{color:#626773;font-size:13px;margin:8px 2px}.mode-page h2{font-size:24px;overflow-wrap:anywhere}.mode-summary{border-radius:14px;background:#fff;padding:16px;margin:12px 0}.mode-grid{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));gap:10px}.mode{min-height:80px;border:1px solid transparent;border-radius:15px;background:#fafbfc;color:#171717;display:flex;align-items:center;gap:10px;padding:15px;text-align:left}.mode.selected{border-color:#171717}.mode:disabled{opacity:.55}.mode small{font-size:11px;margin-left:auto}.practice-main{padding:0;overflow:hidden;display:flex;flex-direction:column}
.bank-entry{color:#141517}ul[aria-label="我的题库"]{list-style:none;padding:0;margin:0}
</style>
