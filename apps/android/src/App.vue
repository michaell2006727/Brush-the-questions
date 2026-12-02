<script setup lang="ts">
import { ref } from 'vue'
import { QuestionType } from '@brush/shared'

const page = ref('题库')
const tabs = ['题库', '练习', '错题', '我的']
const questionTypes = Object.values(QuestionType)
const version = import.meta.env.VITE_APP_VERSION
</script>

<template>
  <div class="shell">
    <header><span>个人刷题</span><small>开发预览 · {{ version }}</small></header>
    <main>
      <p class="eyebrow">{{ page }}</p>
      <h1>{{ page === '题库' ? '你的题库，从这里开始' : page }}</h1>
      <section class="empty" aria-label="当前开发状态">
        <h2>{{ page === '题库' ? '还没有题库' : '功能准备中' }}</h2>
        <p>当前为框架预览。注册登录和题库功能将在后续版本接通。</p>
      </section>
      <a class="preview-link" href="./preview/index.html">查看定版界面体验 <span aria-hidden="true">↗</span></a>
      <p class="hint">体验入口使用示例与本机数据，仅供界面复核。</p>
      <p class="hint">已接入 {{ questionTypes.length }} 种原题题型。</p>
      <a class="hint" href="./notices/index.html">开源声明</a>
    </main>
    <nav aria-label="主导航">
      <button v-for="tab in tabs" :key="tab" type="button" :aria-current="page === tab ? 'page' : undefined" @click="page = tab">{{ tab }}</button>
    </nav>
  </div>
</template>
