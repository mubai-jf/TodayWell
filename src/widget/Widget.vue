<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import type { UnlistenFn } from '@tauri-apps/api/event'
import { api } from '../api'
import type { Entry } from '../types'
import { nowTimeStr, todayStr } from '../lib/date'
import { overdueSourceLabel } from '../lib/todos'

const today = ref(todayStr())
const todayTodos = ref<Entry[]>([])
const overdue = ref<Entry[]>([])
let unlisten: UnlistenFn | undefined
let timer: number | undefined

async function load() {
  today.value = todayStr()
  const day = await api.entries.listByDate(today.value)
  const overdueList = await api.entries.listOverdue(today.value, nowTimeStr())
  const overdueIds = new Set(overdueList.map((e) => e.id))
  todayTodos.value = day.filter(
    (e) => e.kind === 'todo' && e.done_at === null && !overdueIds.has(e.id),
  )
  overdue.value = overdueList
}

onMounted(async () => {
  await load()
  unlisten = await api.entries.onChanged(() => {
    void load()
  })
  timer = window.setInterval(() => {
    void load()
  }, 30_000)
})

onUnmounted(() => {
  unlisten?.()
  if (timer !== undefined) window.clearInterval(timer)
})

const dateLabel = computed(() => {
  const [y, m, d] = today.value.split('-').map(Number)
  const names = ['日', '一', '二', '三', '四', '五', '六']
  return `${m}月${d}日 周${names[new Date(y, m - 1, d).getDay()]}`
})

async function complete(e: Entry) {
  await api.entries.setDone(e.id, true)
}
function open(id?: string) {
  void api.widget.openMain(id)
}
</script>

<template>
  <div class="widget">
    <div class="wh">
      <b @click="open()">今日事</b>
      <span>{{ dateLabel }}</span>
    </div>
    <div class="list">
      <div v-for="e in todayTodos" :key="e.id" class="item">
        <button type="button" class="chk" aria-label="完成" @click.stop="complete(e)"></button>
        <button type="button" class="body" @click="open(e.id)">
          <span class="t">{{ e.title }}</span>
          <span v-if="e.time" class="tag">{{ e.time }}</span>
        </button>
      </div>
      <div v-for="e in overdue" :key="e.id" class="item">
        <button type="button" class="chk" aria-label="完成" @click.stop="complete(e)"></button>
        <button type="button" class="body" @click="open(e.id)">
          <span class="t">{{ e.title }}</span>
          <span class="tag over">{{ overdueSourceLabel(e.date, today, e.time) }}</span>
        </button>
      </div>
      <p v-if="todayTodos.length === 0 && overdue.length === 0" class="empty">
        今天还没有待办，轻松一下吧～
      </p>
    </div>
    <div class="wfoot" @click="open()">今天也要好好爱自己</div>
  </div>
</template>

<style scoped>
.widget {
  height: 100%;
  background: var(--bg);
  border: 1px solid var(--line);
  border-radius: 18px;
  padding: 14px 14px 10px;
  box-shadow: var(--shadow);
  display: flex;
  flex-direction: column;
  overflow: hidden;
  user-select: none;
}
.wh {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 6px;
  flex: none;
}
.wh b {
  font-size: 14px;
  cursor: pointer;
}
.wh span {
  font-size: 11px;
  color: var(--muted);
}
.list {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
}
.item {
  display: flex;
  align-items: flex-start;
  gap: 8px;
  padding: 8px 0;
  border-bottom: 1px dashed #f3eee4;
}
.item:last-child {
  border-bottom: none;
}
.chk {
  width: 17px;
  height: 17px;
  border-radius: 6px;
  border: 1.5px solid #d9d3c5;
  background: #fff;
  flex: none;
  margin-top: 1px;
  padding: 0;
}
.body {
  flex: 1;
  border: none;
  background: transparent;
  text-align: left;
  padding: 0;
  font-family: inherit;
  color: inherit;
  font-size: 13px;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 2px;
}
.body .t {
  white-space: pre-wrap;
  word-break: break-word;
  line-height: 1.4;
}
.tag {
  font-size: 10px;
  border-radius: 99px;
  padding: 0 6px;
  background: var(--butter);
  color: var(--butter-ink);
  margin-left: 4px;
}
.tag.over {
  background: #ffe3cf;
  color: #c1732d;
}
.empty {
  color: var(--muted);
  font-size: 12px;
  text-align: center;
  padding: 30px 0;
  margin: 0;
}
.wfoot {
  flex: none;
  font-size: 11px;
  color: #b3ac9d;
  text-align: center;
  margin-top: 6px;
  border-top: 1px dashed #efe9dd;
  padding-top: 8px;
  cursor: pointer;
}
</style>
