<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { useEntriesStore } from './stores/entries'
import { useProfileStore } from './stores/profile'
import { todayStr } from './lib/date'
import { dailyQuote } from './lib/quotes'
import { loadAccountState } from './lib/account'
import { api, type ReminderFiredPayload } from './api'
import type { UnlistenFn } from '@tauri-apps/api/event'
import CalendarView from './views/CalendarView.vue'
import DayPanel from './views/DayPanel.vue'
import LevelBadge from './components/LevelBadge.vue'
import TitlePanel from './components/TitlePanel.vue'
import SettingsPanel from './components/SettingsPanel.vue'

const store = useEntriesStore()
const profileStore = useProfileStore()

const showTitles = ref(false)
const showSettings = ref(false)
const showYear = ref(false)
const showMonth = ref(false)
const reminderAlert = ref<ReminderFiredPayload | null>(null)
let unlistenReminder: UnlistenFn | undefined
const panelCollapsed = ref(
  typeof localStorage !== 'undefined' && localStorage.getItem('tw-panel-collapsed') === '1',
)

function togglePanel() {
  panelCollapsed.value = !panelCollapsed.value
  try {
    if (typeof localStorage !== 'undefined') {
      localStorage.setItem('tw-panel-collapsed', panelCollapsed.value ? '1' : '0')
    }
  } catch {
    /* 忽略存储失败 */
  }
}

const PANEL_MIN = 280
const PANEL_MAX = 640
const PANEL_DEFAULT = 380

function clampPanelWidth(w: number): number {
  const maxByWindow = Math.max(PANEL_MIN, Math.min(PANEL_MAX, window.innerWidth - 440))
  return Math.min(maxByWindow, Math.max(PANEL_MIN, Math.round(w)))
}

function readPanelWidth(): number {
  try {
    if (typeof localStorage === 'undefined') return PANEL_DEFAULT
    const raw = Number(localStorage.getItem('tw-panel-width'))
    if (Number.isFinite(raw) && raw > 0) return clampPanelWidth(raw)
  } catch {
    /* 忽略读取失败 */
  }
  return clampPanelWidth(PANEL_DEFAULT)
}

const panelWidth = ref(readPanelWidth())
const resizing = ref(false)
let resizeStartX = 0
let resizeStartW = 0

const gridStyle = computed(() =>
  panelCollapsed.value
    ? undefined
    : { gridTemplateColumns: `minmax(0, 1fr) ${panelWidth.value}px` },
)

function onResizeMove(e: PointerEvent) {
  if (!resizing.value) return
  panelWidth.value = clampPanelWidth(resizeStartW - (e.clientX - resizeStartX))
}
function onResizeEnd() {
  if (!resizing.value) return
  resizing.value = false
  document.body.style.cursor = ''
  document.body.style.userSelect = ''
  window.removeEventListener('pointermove', onResizeMove)
  window.removeEventListener('pointerup', onResizeEnd)
  try {
    if (typeof localStorage !== 'undefined') {
      localStorage.setItem('tw-panel-width', String(panelWidth.value))
    }
  } catch {
    /* 忽略存储失败 */
  }
}
function startResize(e: PointerEvent) {
  e.preventDefault()
  resizing.value = true
  resizeStartX = e.clientX
  resizeStartW = panelWidth.value
  document.body.style.cursor = 'col-resize'
  document.body.style.userSelect = 'none'
  window.addEventListener('pointermove', onResizeMove)
  window.addEventListener('pointerup', onResizeEnd)
}
function onWindowResize() {
  panelWidth.value = clampPanelWidth(panelWidth.value)
}
const quote = ref(dailyQuote(todayStr()))
let quoteTimer: number | undefined
let toastTimer: number | undefined

const BASE_YEAR = new Date().getFullYear()
const YEARS = Array.from({ length: 201 }, (_, i) => BASE_YEAR - 100 + i)
const YEARS_START = YEARS[0]
const YEAR_ITEM_H = 36

const yearList = ref<HTMLElement | null>(null)
const yearHighlight = ref(store.viewYear)
let yearRaf = 0

const months = Array.from({ length: 12 }, (_, i) => i + 1)

async function toggleYear() {
  showMonth.value = false
  showYear.value = !showYear.value
  if (!showYear.value) return
  yearHighlight.value = store.viewYear
  await nextTick()
  const el = yearList.value
  if (el) {
    const idx = Math.min(YEARS.length - 1, Math.max(0, store.viewYear - YEARS_START))
    el.scrollTop = idx * YEAR_ITEM_H
  }
}
function toggleMonth() {
  showYear.value = false
  showMonth.value = !showMonth.value
}
function onYearScroll() {
  if (yearRaf) return
  yearRaf = requestAnimationFrame(() => {
    yearRaf = 0
    const el = yearList.value
    if (!el) return
    const idx = Math.min(YEARS.length - 1, Math.max(0, Math.round(el.scrollTop / YEAR_ITEM_H)))
    const y = YEARS[idx]
    if (y !== undefined) yearHighlight.value = y
  })
}
function pickYear(year: number) {
  showYear.value = false
  if (year !== store.viewYear) void store.setMonth(year, store.viewMonth)
}
function pickMonth(month: number) {
  showMonth.value = false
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

async function openSettings() {
  await loadAccountState()
  showSettings.value = true
}

onMounted(() => {
  void store.init()
  void profileStore.init()
  void loadAccountState()
  void api.reminders
    .onFired((payload) => {
      reminderAlert.value = payload
    })
    .then((fn) => {
      unlistenReminder = fn
    })
  window.addEventListener('resize', onWindowResize)
  quoteTimer = window.setInterval(() => {
    const next = dailyQuote(todayStr())
    if (next !== quote.value) quote.value = next
    if (store.today !== todayStr()) void store.reload()
  }, 60_000)
})

onUnmounted(() => {
  if (quoteTimer !== undefined) window.clearInterval(quoteTimer)
  if (toastTimer !== undefined) window.clearTimeout(toastTimer)
  if (yearRaf) cancelAnimationFrame(yearRaf)
  window.removeEventListener('resize', onWindowResize)
  window.removeEventListener('pointermove', onResizeMove)
  window.removeEventListener('pointerup', onResizeEnd)
  unlistenReminder?.()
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
          <span class="picker">
            <button type="button" class="picker-btn" @click="toggleYear">{{ store.viewYear }} 年</button>
            <template v-if="showYear">
              <div class="picker-backdrop" @click="showYear = false"></div>
              <div class="picker-pop year-pop">
                <div ref="yearList" class="year-list" @scroll.passive="onYearScroll">
                  <button
                    v-for="y in YEARS"
                    :key="y"
                    type="button"
                    class="year-item"
                    :class="{ sel: y === yearHighlight }"
                    @click="pickYear(y)"
                  >
                    {{ y }}
                  </button>
                </div>
              </div>
            </template>
          </span>
          <span class="picker">
            <button type="button" class="picker-btn" @click="toggleMonth">{{ store.viewMonth }} 月</button>
            <template v-if="showMonth">
              <div class="picker-backdrop" @click="showMonth = false"></div>
              <div class="picker-pop month-pop">
                <button
                  v-for="m in months"
                  :key="m"
                  type="button"
                  class="picker-item"
                  :class="{ sel: m === store.viewMonth }"
                  @click="pickMonth(m)"
                >
                  {{ m }} 月
                </button>
              </div>
            </template>
          </span>
        </span>
        <button class="navbtn" title="下个月" @click="store.nextMonth()">›</button>
        <button class="pill mint" @click="store.goToday()">回到今天</button>
      </div>
      <button class="gear" title="设置" @click="openSettings">⚙</button>
    </header>

    <main class="content">
      <div class="main-grid" :class="{ collapsed: panelCollapsed }" :style="gridStyle">
        <CalendarView class="cal-col" />
        <div v-if="!panelCollapsed" class="panel-wrap">
          <div
            class="panel-resizer"
            :class="{ dragging: resizing }"
            title="拖动调整小本本宽度"
            @pointerdown="startResize"
          ></div>
          <DayPanel class="panel-col" @collapse="togglePanel" />
        </div>
      </div>
      <button
        v-if="panelCollapsed"
        type="button"
        class="panel-tab"
        title="展开小本本"
        @click="togglePanel"
      >
        <span class="tab-arrow">‹</span><span>小本本</span>
      </button>
    </main>

    <footer class="footer">{{ quote }}</footer>

    <TitlePanel v-if="showTitles" @close="showTitles = false" />
    <SettingsPanel v-if="showSettings" @close="showSettings = false" />

    <div v-if="reminderAlert" class="reminder-card" role="alert">
      <div class="reminder-head">⏰ 到点提醒</div>
      <ul class="reminder-list">
        <li v-for="item in reminderAlert.items" :key="item.id">{{ item.title }}</li>
      </ul>
      <button type="button" class="pill mint reminder-ok" @click="reminderAlert = null">
        知道了
      </button>
    </div>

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
.main-grid.collapsed {
  grid-template-columns: minmax(0, 1fr);
}
.panel-tab {
  position: fixed;
  right: 0;
  top: 50%;
  transform: translateY(-50%);
  writing-mode: vertical-rl;
  display: flex;
  align-items: center;
  gap: 6px;
  padding: 12px 6px;
  border: 1px solid var(--line);
  border-right: none;
  border-radius: 10px 0 0 10px;
  background: #fff;
  color: var(--mint-ink);
  font-family: inherit;
  font-size: 12px;
  letter-spacing: 2px;
  box-shadow: var(--shadow);
  cursor: pointer;
  z-index: 20;
}
.panel-tab:hover {
  background: var(--mint);
}
.tab-arrow {
  font-size: 13px;
  letter-spacing: 0;
  transform: rotate(90deg);
}
.cal-col,
.panel-col {
  min-height: 0;
  height: 100%;
}
.panel-wrap {
  position: relative;
  min-height: 0;
  height: 100%;
  min-width: 0;
}
.panel-col {
  width: 100%;
}
.panel-resizer {
  position: absolute;
  left: -14px;
  top: 0;
  bottom: 0;
  width: 14px;
  cursor: col-resize;
  z-index: 15;
  touch-action: none;
}
.panel-resizer::after {
  content: '';
  position: absolute;
  top: 50%;
  left: 50%;
  transform: translate(-50%, -50%);
  width: 4px;
  height: 40px;
  border-radius: 99px;
  background: transparent;
  transition: background 0.15s;
}
.panel-resizer:hover::after,
.panel-resizer.dragging::after {
  background: var(--mint-deep);
}
.picker {
  position: relative;
  display: inline-block;
}
.picker-btn {
  font: inherit;
  font-size: var(--fs-title);
  font-weight: 700;
  color: var(--ink);
  background: transparent;
  border: none;
  border-radius: 8px;
  padding: 2px 6px;
  cursor: pointer;
}
.picker-btn:hover {
  background: #fff3e0;
}
.picker-backdrop {
  position: fixed;
  inset: 0;
  z-index: 30;
}
.picker-pop {
  position: absolute;
  top: calc(100% + 8px);
  left: 50%;
  transform: translateX(-50%);
  z-index: 31;
  background: #fff;
  border: 1px solid var(--line);
  border-radius: 14px;
  box-shadow: var(--shadow);
  padding: 10px;
  display: grid;
  gap: 4px;
}
.year-pop {
  width: 132px;
  padding: 0;
  overflow: hidden;
}
.year-list {
  height: 216px;
  overflow-y: auto;
  scroll-snap-type: y mandatory;
  scrollbar-width: none;
  mask-image: linear-gradient(to bottom, transparent, #000 14%, #000 86%, transparent);
  -webkit-mask-image: linear-gradient(to bottom, transparent, #000 14%, #000 86%, transparent);
}
.year-list::before,
.year-list::after {
  content: '';
  display: block;
  height: 90px;
}
.year-list::-webkit-scrollbar {
  display: none;
}
.year-item {
  display: block;
  width: calc(100% - 16px);
  margin: 0 8px;
  height: 36px;
  line-height: 36px;
  border: none;
  background: transparent;
  font-family: inherit;
  font-size: 15px;
  color: var(--ink);
  scroll-snap-align: center;
  cursor: pointer;
  padding: 0;
  border-radius: 8px;
}
.year-item:hover {
  background: #f4faf6;
}
.year-item.sel {
  background: var(--mint);
  color: var(--mint-ink);
  font-weight: 700;
}
.month-pop {
  width: 228px;
  grid-template-columns: repeat(4, 1fr);
}
.picker-item {
  border: none;
  background: transparent;
  border-radius: 8px;
  padding: 7px 0;
  font-family: inherit;
  font-size: var(--fs-small);
  color: var(--ink);
  cursor: pointer;
}
.picker-item:hover {
  background: #f4faf6;
}
.picker-item.sel {
  background: var(--mint);
  color: var(--mint-ink);
  font-weight: 700;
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
.reminder-card {
  position: fixed;
  top: 70px;
  left: 50%;
  transform: translateX(-50%);
  width: 340px;
  max-width: calc(100vw - 48px);
  background: #fff;
  border: 1px solid #ffe2b8;
  border-radius: 16px;
  box-shadow: 0 14px 36px rgba(140, 100, 40, 0.18);
  padding: 16px 20px;
  text-align: center;
  z-index: 80;
}
.reminder-head {
  font-size: var(--fs-heading);
  font-weight: 700;
  color: #a8732a;
  margin-bottom: 8px;
}
.reminder-list {
  list-style: none;
  margin: 0 0 12px;
  padding: 0;
  max-height: 180px;
  overflow-y: auto;
}
.reminder-list li {
  font-size: var(--fs-body);
  font-weight: 600;
  color: var(--ink);
  padding: 4px 0;
  word-break: break-word;
}
.reminder-ok {
  padding: 7px 20px;
  font-size: var(--fs-small);
  font-weight: 600;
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
