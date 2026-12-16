<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { useEntriesStore } from './stores/entries'
import { todayStr } from './lib/date'
import { dailyQuote } from './lib/quotes'
import CalendarView from './views/CalendarView.vue'
import DayPanel from './views/DayPanel.vue'

let quoteTimer: number | undefined
const quote = ref(dailyQuote(todayStr()))

onMounted(() => {
  quoteTimer = window.setInterval(() => {
    const next = dailyQuote(todayStr())
    if (next !== quote.value) quote.value = next
    // 跨天时也刷新 store 的“今天”与逾期列表
    if (store.today !== todayStr()) void store.reload()
  }, 60_000)
})

onUnmounted(() => {
  if (quoteTimer !== undefined) window.clearInterval(quoteTimer)
})

const store = useEntriesStore()

const years = computed(() => {
  const base = new Date().getFullYear()
  const set = new Set<number>()
  for (let y = base - 5; y <= base + 5; y++) set.add(y)
  set.add(store.viewYear)
  return [...set].sort((a, b) => a - b)
})
const months = Array.from({ length: 12 }, (_, i) => i + 1)

function onYearChange(e: Event) {
  const year = Number((e.target as HTMLSelectElement).value)
  void store.setMonth(year, store.viewMonth)
}
function onMonthChange(e: Event) {
  const month = Number((e.target as HTMLSelectElement).value)
  void store.setMonth(store.viewYear, month)
}

onMounted(() => {
  void store.init()
})
</script>

<template>
  <div class="app-shell">
    <header class="topbar">
      <div class="topbar-left"></div>
      <div class="month-nav">
        <button class="navbtn" title="上个月" @click="store.prevMonth()">‹</button>
        <span class="month-title">
          <select class="month-select" :value="store.viewYear" @change="onYearChange">
            <option v-for="y in years" :key="y" :value="y">{{ y }}</option>
          </select>
          年
          <select class="month-select" :value="store.viewMonth" @change="onMonthChange">
            <option v-for="m in months" :key="m" :value="m">{{ m }}</option>
          </select>
          月
        </span>
        <button class="navbtn" title="下个月" @click="store.nextMonth()">›</button>
        <button class="pill mint" @click="store.goToday()">回到今天</button>
      </div>
      <button class="gear" title="设置">⚙</button>
    </header>

    <main class="content">
      <div class="main-grid">
        <CalendarView class="cal-col" />
        <DayPanel class="panel-col" />
      </div>
    </main>

    <footer class="footer">{{ quote }}</footer>
  </div>
</template>

<style scoped>
.main-grid {
  display: grid;
  grid-template-columns: minmax(0, 1.5fr) minmax(280px, 1fr);
  gap: 20px;
  min-height: 100%;
  align-items: stretch;
}
.cal-col {
  min-height: 0;
}
.panel-col {
  min-height: 0;
}
@media (max-width: 820px) {
  .main-grid {
    grid-template-columns: 1fr;
  }
}
</style>
