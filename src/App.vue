<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from 'vue'
import { useEntriesStore } from './stores/entries'
import { useProfileStore } from './stores/profile'
import { todayStr } from './lib/date'
import { dailyQuote } from './lib/quotes'
import { accountState, loadAccountState } from './lib/account'
import { api } from './api'
import type { UnlistenFn } from '@tauri-apps/api/event'
import { getCurrentWindow } from '@tauri-apps/api/window'
import CalendarView from './views/CalendarView.vue'
import DayPanel from './views/DayPanel.vue'
import LevelBadge from './components/LevelBadge.vue'
import TitlePanel from './components/TitlePanel.vue'
import SettingsPanel from './components/SettingsPanel.vue'

const store = useEntriesStore()
const profileStore = useProfileStore()

const isWindows =
  typeof document !== 'undefined' && document.body.classList.contains('is-windows')
const isMaximized = ref(false)
const hoveredWinBtn = ref<'min' | 'max' | 'close' | null>(null)
let unlistenResize: UnlistenFn | undefined

function getWin() {
  return getCurrentWindow()
}
async function syncMaximized() {
  try {
    isMaximized.value = await getWin().isMaximized()
  } catch {
    /* 忽略 */
  }
}
function minimizeWindow() {
  hoveredWinBtn.value = null
  void getWin().minimize()
}
function toggleMaximizeWindow() {
  void getWin()
    .toggleMaximize()
    .then(() => syncMaximized())
    .catch(() => {})
}
function closeWindow() {
  void getWin().close()
}
function clearWinBtnHover() {
  hoveredWinBtn.value = null
}
type WinResizeCorner = 'NorthWest' | 'NorthEast' | 'SouthWest' | 'SouthEast'
function startWinResize(direction: WinResizeCorner) {
  void getWin().startResizeDragging(direction)
}

const showTitles = ref(false)
const showSettings = ref(false)
const showYear = ref(false)
const showMonth = ref(false)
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
let overdueTimer: number | undefined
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
  () => store.createRequest,
  (req) => {
    if (req && panelCollapsed.value) {
      panelCollapsed.value = false
      try {
        if (typeof localStorage !== 'undefined') {
          localStorage.setItem('tw-panel-collapsed', '0')
        }
      } catch {
        /* 忽略存储失败 */
      }
    }
  },
  { flush: 'sync' },
)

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

const syncBusy = ref(false)
const syncToast = ref('')
let syncToastTimer: number | undefined

function showSyncError(text: string) {
  syncToast.value = `同步失败：${text}`
  if (syncToastTimer !== undefined) window.clearTimeout(syncToastTimer)
  syncToastTimer = window.setTimeout(() => {
    syncToast.value = ''
  }, 3000)
}

async function refreshFromCloud() {
  if (syncBusy.value) return
  syncBusy.value = true
  try {
    const state = await api.sync.now()
    if (state.last_error) showSyncError(state.last_error)
  } catch (e) {
    showSyncError(String(e))
  } finally {
    syncBusy.value = false
  }
}

onMounted(() => {
  void store.init()
  void profileStore.init()
  void loadAccountState()
  window.addEventListener('resize', onWindowResize)
  if (isWindows) {
    void syncMaximized()
    window.addEventListener('blur', clearWinBtnHover)
    window.addEventListener('focus', clearWinBtnHover)
    void getWin()
      .onResized(() => {
        void syncMaximized()
      })
      .then((fn) => {
        unlistenResize = fn
      })
  }
  quoteTimer = window.setInterval(() => {
    const next = dailyQuote(todayStr())
    if (next !== quote.value) quote.value = next
    if (store.today !== todayStr()) void store.reload()
  }, 60_000)
  overdueTimer = window.setInterval(() => {
    void store.refreshOverdue()
  }, 20_000)
})

onUnmounted(() => {
  if (quoteTimer !== undefined) window.clearInterval(quoteTimer)
  if (overdueTimer !== undefined) window.clearInterval(overdueTimer)
  if (toastTimer !== undefined) window.clearTimeout(toastTimer)
  if (syncToastTimer !== undefined) window.clearTimeout(syncToastTimer)
  if (yearRaf) cancelAnimationFrame(yearRaf)
  window.removeEventListener('resize', onWindowResize)
  window.removeEventListener('pointermove', onResizeMove)
  window.removeEventListener('pointerup', onResizeEnd)
  unlistenResize?.()
  window.removeEventListener('blur', clearWinBtnHover)
  window.removeEventListener('focus', clearWinBtnHover)
})
</script>

<template>
  <div class="app-shell">
    <div v-if="isWindows" class="win-titlebar">
      <div class="win-title" data-tauri-drag-region>今日事 TodayWell</div>
      <div class="win-controls" @mouseleave="clearWinBtnHover">
        <button
          type="button"
          class="win-btn"
          :class="{ hovered: hoveredWinBtn === 'min' }"
          title="最小化"
          @mouseenter="hoveredWinBtn = 'min'"
          @mouseleave="clearWinBtnHover"
          @click="minimizeWindow"
        >
          <svg viewBox="0 0 10 10" width="10" height="10" aria-hidden="true">
            <path d="M1 5h8" stroke="currentColor" stroke-width="1" />
          </svg>
        </button>
        <button
          type="button"
          class="win-btn"
          :class="{ hovered: hoveredWinBtn === 'max' }"
          :title="isMaximized ? '还原' : '最大化'"
          @mouseenter="hoveredWinBtn = 'max'"
          @mouseleave="clearWinBtnHover"
          @click="toggleMaximizeWindow"
        >
          <svg v-if="!isMaximized" viewBox="0 0 10 10" width="10" height="10" aria-hidden="true">
            <rect x="1" y="1" width="8" height="8" fill="none" stroke="currentColor" stroke-width="1" />
          </svg>
          <svg v-else viewBox="0 0 10 10" width="10" height="10" aria-hidden="true">
            <path d="M3 1h6v6M1 3h6v6H1z" fill="none" stroke="currentColor" stroke-width="1" />
          </svg>
        </button>
        <button
          type="button"
          class="win-btn win-close"
          :class="{ hovered: hoveredWinBtn === 'close' }"
          title="关闭"
          @mouseenter="hoveredWinBtn = 'close'"
          @mouseleave="clearWinBtnHover"
          @click="closeWindow"
        >
          <svg viewBox="0 0 10 10" width="10" height="10" aria-hidden="true">
            <path d="M1 1l8 8M9 1L1 9" stroke="currentColor" stroke-width="1" />
          </svg>
        </button>
      </div>
    </div>
    <template v-if="isWindows">
      <div class="win-corner nw" @pointerdown.prevent="startWinResize('NorthWest')"></div>
      <div class="win-corner ne" @pointerdown.prevent="startWinResize('NorthEast')"></div>
      <div class="win-corner sw" @pointerdown.prevent="startWinResize('SouthWest')"></div>
      <div class="win-corner se" @pointerdown.prevent="startWinResize('SouthEast')"></div>
    </template>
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
      <div class="topbar-right">
        <button
          v-if="accountState.logged_in && accountState.sync_enabled"
          type="button"
          class="gear refresh-btn"
          :class="{ spinning: syncBusy }"
          :disabled="syncBusy"
          :title="syncBusy ? '正在同步…' : '刷新'"
          aria-label="刷新"
          @click="refreshFromCloud"
        >
          <svg
            viewBox="0 0 24 24"
            width="15"
            height="15"
            fill="none"
            stroke="currentColor"
            stroke-width="2"
            stroke-linecap="round"
            stroke-linejoin="round"
            aria-hidden="true"
          >
            <path d="M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8" />
            <path d="M21 3v5h-5" />
            <path d="M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16" />
            <path d="M8 16H3v5" />
          </svg>
        </button>
        <button class="gear" title="设置" @click="openSettings">⚙</button>
      </div>
    </header>

    <main class="content">
      <div class="main-grid" :class="{ collapsed: panelCollapsed }" :style="gridStyle">
        <CalendarView class="cal-col" />
        <div class="panel-wrap">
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

    <Transition name="pop">
      <div v-if="syncToast" class="sync-toast">{{ syncToast }}</div>
    </Transition>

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
.win-titlebar {
  flex: none;
  height: 32px;
  display: flex;
  align-items: stretch;
  background: var(--bg);
  color: var(--ink);
  user-select: none;
  -webkit-user-select: none;
}
.win-title {
  flex: 1;
  min-width: 0;
  display: flex;
  align-items: center;
  padding-left: 12px;
  font-size: 12px;
  letter-spacing: 0.2px;
}
.win-controls {
  display: flex;
  align-items: stretch;
}
.win-btn {
  width: 44px;
  border: none;
  background: transparent;
  color: var(--ink);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  padding: 0;
  transition: background 0.12s;
}
.win-btn.hovered {
  background: rgba(120, 100, 60, 0.1);
}
.win-btn.win-close.hovered {
  background: #e81123;
  color: #fff;
}
.win-corner {
  position: fixed;
  width: 8px;
  height: 8px;
  z-index: 90;
}
.win-corner.nw {
  left: 0;
  top: 0;
  cursor: nwse-resize;
}
.win-corner.ne {
  right: 0;
  top: 0;
  cursor: nesw-resize;
}
.win-corner.sw {
  left: 0;
  bottom: 0;
  cursor: nesw-resize;
}
.win-corner.se {
  right: 0;
  bottom: 0;
  cursor: nwse-resize;
}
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
.main-grid.collapsed .panel-wrap {
  display: none;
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
.topbar-right {
  display: inline-flex;
  align-items: center;
  gap: 8px;
  justify-self: end;
}
.refresh-btn {
  padding: 0;
}
.refresh-btn:disabled {
  cursor: default;
}
.refresh-btn svg {
  display: block;
}
.refresh-btn.spinning svg {
  animation: refresh-spin 0.9s linear infinite;
}
@keyframes refresh-spin {
  to {
    transform: rotate(360deg);
  }
}
.sync-toast {
  position: fixed;
  top: 56px;
  left: 50%;
  transform: translateX(-50%);
  max-width: 72%;
  background: #fff;
  border: 1px solid var(--line);
  border-radius: 999px;
  padding: 8px 18px;
  box-shadow: var(--shadow);
  font-size: 12px;
  color: var(--pink-ink);
  text-align: center;
  z-index: 70;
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
