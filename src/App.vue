<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import { useEntriesStore } from './stores/entries'
import { useProfileStore } from './stores/profile'
import { todayStr } from './lib/date'
import { dailyQuote } from './lib/quotes'
import CalendarView from './views/CalendarView.vue'
import DayPanel from './views/DayPanel.vue'
import LevelBadge from './components/LevelBadge.vue'
import TitlePanel from './components/TitlePanel.vue'
import SettingsPanel from './components/SettingsPanel.vue'

const store = useEntriesStore()
const profileStore = useProfileStore()

const showTitles = ref(false)
const showSettings = ref(false)
const quote = ref(dailyQuote(todayStr()))
let quoteTimer: number | undefined
let toastTimer: number | undefined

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

watch(
  () => profileStore.levelUpToast,
  (toast) => {
    if (!toast) return
    if (toastTimer !== undefined) window.clearTimeout(toastTimer)
    toastTimer = window.setTimeout(() => profileStore.dismissLevelUp(), 3000)
  },
)

onMounted(() => {
  void store.init()
  void profileStore.init()
  quoteTimer = window.setInterval(() => {
    const next = dailyQuote(todayStr())
    if (next !== quote.value) quote.value = next
    if (store.today !== todayStr()) void store.reload()
  }, 60_000)
})

onUnmounted(() => {
  if (quoteTimer !== undefined) window.clearInterval(quoteTimer)
  if (toastTimer !== undefined) window.clearTimeout(toastTimer)
})
</script>

<template>
  <div class="app-shell">
    <header class="topbar">
      <div class="topbar-left">
        <LevelBadge @open="showTitles = true" />
      </div>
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
      <button class="gear" title="设置" @click="showSettings = true">⚙</button>
    </header>

    <main class="content">
      <div class="main-grid">
        <CalendarView class="cal-col" />
        <DayPanel class="panel-col" />
      </div>
    </main>

    <footer class="footer">{{ quote }}</footer>

    <TitlePanel v-if="showTitles" @close="showTitles = false" />
    <SettingsPanel v-if="showSettings" @close="showSettings = false" />

    <Transition name="pop">
      <div v-if="profileStore.levelUpToast" class="levelup-toast">
        <b>升到 Lv.{{ profileStore.levelUpToast.level }} 啦！</b>
        <p v-if="profileStore.levelUpToast.new_titles.length > 0">
          解锁新称呼：{{ profileStore.levelUpToast.new_titles.map((t) => t.name).join('、') }} · 继续加油呀
        </p>
        <p v-else>继续加油呀</p>
      </div>
    </Transition>
  </div>
</template>

<style scoped>
.main-grid {
  flex: 1;
  min-height: 0;
  display: grid;
  grid-template-columns: minmax(0, 1.5fr) minmax(280px, 1fr);
  grid-template-rows: minmax(0, 1fr);
  gap: 20px;
  align-items: stretch;
}
.cal-col,
.panel-col {
  min-height: 0;
  height: 100%;
}
.levelup-toast {
  position: fixed;
  top: 22px;
  left: 50%;
  transform: translateX(-50%);
  background: #fff;
  border: 1px solid var(--line);
  border-radius: 16px;
  padding: 12px 22px;
  box-shadow: var(--shadow);
  text-align: center;
  min-width: 300px;
  z-index: 70;
}
.levelup-toast b {
  font-size: 16px;
  color: #3e8c68;
}
.levelup-toast p {
  font-size: 12px;
  color: #8d8a80;
  margin: 4px 0 0;
}
.pop-enter-active,
.pop-leave-active {
  transition: opacity 0.3s, transform 0.3s;
}
.pop-enter-from,
.pop-leave-to {
  opacity: 0;
  transform: translate(-50%, -6px);
}
@media (max-width: 820px) {
  .main-grid {
    grid-template-columns: 1fr;
    grid-template-rows: minmax(0, 1fr) minmax(0, 1fr);
  }
}
</style>
