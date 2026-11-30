<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import AccountView from './AccountView.vue'
import { auth, message, type AuthError, type Session } from './auth'
import { invoke, isTauri, type PluginListener } from '@tauri-apps/api/core'
import { onBackButtonPress } from '@tauri-apps/api/app'
import licenseText from '../../../LICENSE?raw'
import attributionText from '../../../NOTICE?raw'
const page = ref('题库'), previousPage = ref('题库'), pendingTarget = ref('题库')
const loginVisible = ref(false), session = ref<Session | null>(null), verified = ref(false)
const notice = ref(''), busy = ref(false)
const showNotices = ref(false)
const tabs = ['题库', '练习', '错题', '我的']
const signedIn = computed(() => session.value !== null && verified.value)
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
    else if (showNotices.value) showNotices.value = false
    else if (page.value !== '题库') page.value = '题库'
    else if (canGoBack) history.back()
    else void invoke('auth_exit').catch(() => {})
  }).then(listener => { backListener = listener }).catch(() => {})
})
onUnmounted(() => { clearInterval(timer); document.removeEventListener('visibilitychange', foreground); window.removeEventListener('focus', foreground); void backListener?.unregister() })
</script>
<template>
  <div class="shell">
    <AccountView v-if="loginVisible" @cancel="cancel" @success="authenticated" @busy="busy = $event" />
    <section v-else-if="showNotices" class="account-screen">
      <button class="back-link" type="button" @click="showNotices = false">‹ 返回</button>
      <h1>开源声明</h1><pre class="license-text">{{ attributionText }}{{ licenseText }}</pre>
    </section>
    <template v-else>
      <header><span>个人刷题</span><button class="account-entry" type="button" @click="requireAccount('我的')">{{ signedIn ? session?.account.username : '登录 / 注册' }}</button></header>
      <main>
        <p class="eyebrow">{{ page }}</p>
        <h1>{{ page === '题库' ? '你的题库，从这里开始' : page }}</h1>
        <section v-if="page === '题库'" class="empty">
          <h2>{{ signedIn ? '还没有题库' : '把自己的题目，随时带在身边' }}</h2>
          <p>{{ signedIn ? '导入题目后，即可开始练习。' : '导入已有题目，整理原题与原答案。' }}</p>
          <button class="primary" type="button" @click="requireAccount('导入题目')">导入题目</button>
        </section>
        <section v-else-if="!signedIn" class="empty"><h2>请重新登录</h2><button class="primary" type="button" @click="requireAccount(page)">登录</button></section>
        <section v-else-if="page === '我的'" class="empty"><h2>{{ session?.account.username }}</h2><p>已登录</p><button class="primary" type="button" :disabled="busy" @click="logout">{{ busy ? '请稍候…' : '退出登录' }}</button></section>
        <section v-else class="empty"><h2>功能准备中</h2><p>{{ page === '导入题目' ? '导入功能将在后续版本开放。' : '题库与练习功能将在后续版本开放。' }}</p></section>
        <output v-if="notice" class="feedback" role="status">{{ notice }}</output>
        <button class="hint back-link" type="button" @click="showNotices = true">开源声明</button>
      </main>
      <nav aria-label="主导航"><button v-for="tab in tabs" :key="tab" type="button" :aria-current="page === tab || (tab === '题库' && page === '导入题目') ? 'page' : undefined" @click="navigate(tab)">{{ tab }}</button></nav>
    </template>
  </div>
</template>
