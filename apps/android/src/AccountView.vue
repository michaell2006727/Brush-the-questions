<script setup lang="ts">
import { onUnmounted, ref } from 'vue'
import { auth, message, type Session } from './auth'
const emit = defineEmits<{ cancel: []; success: [session: Session]; busy: [value: boolean] }>()
const registering = ref(false), username = ref(''), password = ref(''), confirmation = ref('')
const reveal = ref(false), pending = ref(false), error = ref(''), notice = ref('')
const accountRange = [3, 16] as const
const passwordRange = [8, 24] as const
function switchMode() {
  registering.value = !registering.value; password.value = ''; confirmation.value = ''; error.value = ''; notice.value = ''; reveal.value = false
}
async function submit() {
  if (pending.value) return
  error.value = ''; notice.value = ''
  const account = username.value.trim()
  if (registering.value) {
    const accountLength = [...account].length
    const passwordLength = [...password.value].length
    if (accountLength < accountRange[0] || accountLength > accountRange[1]) {
      error.value = `账号须为 ${accountRange.join('–')} 个字符。`
      return
    }
    if (passwordLength < passwordRange[0] || passwordLength > passwordRange[1]) {
      error.value = `密码须为 ${passwordRange.join('–')} 个字符。`
      return
    }
  }
  if (registering.value && password.value !== confirmation.value) { error.value = '两次输入的密码不一致。'; return }
  pending.value = true; emit('busy', true)
  let registered = false
  try {
    if (registering.value) { await auth.register(account, password.value, confirmation.value); registered = true }
    const session = await auth.login(account, password.value)
    password.value = ''; confirmation.value = ''; emit('success', session)
  } catch (failure) {
    error.value = message(failure)
    if (registered) { registering.value = false; notice.value = '账号已注册，请登录。' }
    password.value = ''; confirmation.value = ''
  } finally { pending.value = false; emit('busy', false) }
}
onUnmounted(() => { password.value = ''; confirmation.value = '' })
</script>
<template>
  <section class="account-screen">
    <button class="back-link" type="button" :disabled="pending" @click="emit('cancel')">‹ 返回</button>
    <form class="account-form" @submit.prevent="submit">
      <h1>{{ registering ? '注册账号' : '登录' }}</h1>
      <label class="login-field">
        <svg viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="7" r="3.5"/><path d="M4 21v-3a8 8 0 0 1 16 0v3Z"/></svg>
        <input v-model="username" aria-label="账号" placeholder="账号" autocomplete="username" required :disabled="pending" autocapitalize="none" spellcheck="false">
      </label>
      <label class="login-field">
        <svg viewBox="0 0 24 24" aria-hidden="true"><rect x="5" y="10" width="14" height="11" rx="2"/><path d="M8 10V6a4 4 0 0 1 8 0v4M12 14v3"/></svg>
        <input v-model="password" aria-label="密码" placeholder="密码" :type="reveal ? 'text' : 'password'" :autocomplete="registering ? 'new-password' : 'current-password'" required :disabled="pending">
        <button class="eye" type="button" :aria-label="reveal ? '隐藏密码' : '显示密码'" :aria-pressed="reveal" :disabled="pending" @click="reveal = !reveal"><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M2 12s4-6 10-6 10 6 10 6-4 6-10 6S2 12 2 12Z"/><circle cx="12" cy="12" r="2.5"/></svg></button>
      </label>
      <label v-if="registering" class="login-field">
        <svg viewBox="0 0 24 24" aria-hidden="true"><rect x="5" y="10" width="14" height="11" rx="2"/><path d="M8 10V6a4 4 0 0 1 8 0v4"/></svg>
        <input v-model="confirmation" aria-label="确认密码" placeholder="确认密码" :type="reveal ? 'text' : 'password'" autocomplete="new-password" required :disabled="pending">
      </label>
      <p v-if="registering" class="hint">账号 {{ accountRange.join('–') }} 位，可用文字、数字和 _ . -。密码 {{ passwordRange.join('–') }} 位。</p>
      <p v-if="error" class="form-error" role="alert">{{ error }}</p>
      <p v-if="notice" role="status" class="hint">{{ notice }}</p>
      <button class="primary" type="submit" :disabled="pending">{{ pending ? '请稍候…' : registering ? '注册账号' : '登录' }}</button>
      <div class="account-alt">{{ registering ? '已有账号？' : '没有账号？' }} <button type="button" :disabled="pending" @click="switchMode">{{ registering ? '返回登录' : '注册账号' }}</button></div>
    </form>
  </section>
</template>
