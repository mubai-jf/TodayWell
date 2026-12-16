<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref, watch } from 'vue'
import { useEntriesStore } from '../stores/entries'
import { countKindsByDate, monthGrid, type KindCounts } from '../lib/calendar'
import { dayMark, ensureYearData, holidaysVersion } from '../lib/holidays'
import { lunarLabel } from '../lib/lunar'
import { doneIcon } from '../lib/prefs'
import { pad2, shiftMonth } from '../lib/date'
import { api } from '../api'

const store = useEntriesStore()
const isWindows =
  typeof document !== 'undefined' && document.body.classList.contains('is-windows')
const WEEKDAYS = ['一', '二', '三', '四', '五', '六', '日']

const RANGE = 12
const scroller = ref<HTMLElement | null>(null)
const anchor = reactive({ year: store.viewYear, month: store.viewMonth })
const currentIndex = ref(RANGE)
const monthCounts = reactive<Record<string, Record<string, KindCounts>>>({})
const loading = new Set<string>()
let scrollRafId = 0
let resizeObserver: ResizeObserver | undefined
let lastHeight = 0

function keyOf(year: number, month: number): string {
  return `${year}-${pad2(month)}`
}

const monthsList = computed(() => {
  const list: { year: number; month: number; key: string }[] = []
  for (let i = -RANGE; i <= RANGE; i++) {
    const { year, month } = shiftMonth(anchor.year, anchor.month, i)
    list.push({ year, month, key: keyOf(year, month) })
  }
  return list
})

function prevDate(dateStr: string): string {
  const [y, m, d] = dateStr.split('-').map(Number)
  const dt = new Date(y, m - 1, d - 1)
  return `${dt.getFullYear()}-${pad2(dt.getMonth() + 1)}-${pad2(dt.getDate())}`
}

function buildWeeks(year: number, month: number) {
  void holidaysVersion.value
  const ym = keyOf(year, month)
  const countsMap = monthCounts[ym] ?? {}
  return monthGrid(year, month).map((week) =>
    week.map((key) => {
      const inMonth = key.slice(0, 7) === ym
      if (!inMonth) {
        return {
          key,
          day: Number(key.slice(8)),
          label: '',
          subLabel: '',
          subHighlight: false,
          todos: 0,
          todoDone: 0,
          notes: 0,
          inMonth: false,
          classes: {
            out: true,
            today: false,
            selected: false,
            weekend: false,
            holiday: false,
            workday: false,
          },
        }
      }
      const mark = dayMark(key)
      let label = ''
      if (mark.type === 'holiday') {
        const pm = dayMark(prevDate(key))
        label = pm.type === 'holiday' && pm.name === mark.name ? '休' : mark.name
      } else if (mark.type === 'workday') {
        label = '班'
      }
      let subLabel = ''
      let subHighlight = false
      if (!label) {
        const lunar = lunarLabel(key)
        if (lunar) {
          subLabel = lunar.text
          subHighlight = lunar.highlight
        }
      }
      const counts = countsMap[key] ?? { todo: 0, done: 0, note: 0 }
      return {
        key,
        day: Number(key.slice(8)),
        label,
        subLabel,
        subHighlight,
        todos: counts.todo,
        todoDone: counts.done,
        notes: counts.note,
        inMonth: true,
        classes: {
          out: false,
          today: key === store.today,
          selected: key === store.selectedDate,
          weekend: mark.type === 'weekend',
          holiday: mark.type === 'holiday',
          workday: mark.type === 'workday',
        },
      }
    }),
  )
}

const pages = computed(() =>
  monthsList.value.map((m) => ({
    ...m,
    weeks: buildWeeks(m.year, m.month),
  })),
)

async function ensureMonth(year: number, month: number) {
  const key = keyOf(year, month)
  if (monthCounts[key] || loading.has(key)) return
  loading.add(key)
  try {
    const list = await api.entries.listMonth(year, month)
    monthCounts[key] = countKindsByDate(list)
  } catch {
    /* 忽略单个预览月加载失败 */
  } finally {
    loading.delete(key)
  }
}

function ensureAround(year: number, month: number) {
  for (const delta of [-1, 0, 1]) {
    const s = shiftMonth(year, month, delta)
    void ensureMonth(s.year, s.month)
  }
}

function scrollToIndex(idx: number) {
  const el = scroller.value
  if (!el) return
  el.scrollTop = idx * el.clientHeight
}

function onScrollFrame() {
  scrollRafId = 0
  const el = scroller.value
  if (!el) return
  const h = el.clientHeight
  if (h <= 0) return
  const idx = Math.min(2 * RANGE, Math.max(0, Math.round(el.scrollTop / h)))
  currentIndex.value = idx
  const vm = monthsList.value[idx]
  if (!vm) return
  const monthChanged = store.viewYear !== vm.year || store.viewMonth !== vm.month
  if (monthChanged) {
    void store.setMonth(vm.year, vm.month)
    void ensureYearData(vm.year)
  }
  ensureAround(vm.year, vm.month)
}

function onScroll() {
  if (scrollRafId) return
  scrollRafId = requestAnimationFrame(onScrollFrame)
}

watch(
  () => [store.viewYear, store.viewMonth],
  async () => {
    const y = store.viewYear
    const m = store.viewMonth
    const cur = monthsList.value[currentIndex.value]
    if (cur && cur.year === y && cur.month === m) return
    await nextTick()
    const idx = monthsList.value.findIndex((p) => p.year === y && p.month === m)
    if (idx >= 0) {
      currentIndex.value = idx
      scrollToIndex(idx)
    } else {
      anchor.year = y
      anchor.month = m
      currentIndex.value = RANGE
      await nextTick()
      scrollToIndex(RANGE)
    }
    ensureAround(y, m)
    void ensureYearData(y)
  },
)

watch(
  () => store.monthEntries,
  () => {
    const key = keyOf(store.viewYear, store.viewMonth)
    delete monthCounts[key]
    ensureAround(store.viewYear, store.viewMonth)
  },
)

onMounted(async () => {
  await nextTick()
  const el = scroller.value
  if (el) {
    lastHeight = el.clientHeight
    el.scrollTop = RANGE * el.clientHeight
  }
  ensureAround(store.viewYear, store.viewMonth)
  void ensureYearData(store.viewYear)
  resizeObserver = new ResizeObserver(() => {
    const cur = scroller.value
    if (!cur) return
    const h = cur.clientHeight
    if (h > 0 && h !== lastHeight) {
      lastHeight = h
      cur.scrollTop = currentIndex.value * h
    }
  })
  if (el) resizeObserver.observe(el)
})

onBeforeUnmount(() => {
  resizeObserver?.disconnect()
  if (scrollRafId) cancelAnimationFrame(scrollRafId)
})

function onCellClick(key: string, inMonth: boolean) {
  if (!inMonth) return
  void store.selectDate(key)
}

const ctxMenu = ref<{ key: string; x: number; y: number } | null>(null)

function openCtxMenu(e: MouseEvent, key: string, inMonth: boolean) {
  e.preventDefault()
  e.stopPropagation()
  if (!inMonth) return
  const width = 140
  const height = 96
  const x = Math.max(8, Math.min(e.clientX, window.innerWidth - width - 8))
  const y = Math.max(8, Math.min(e.clientY, window.innerHeight - height - 8))
  ctxMenu.value = { key, x, y }
}

function closeCtxMenu() {
  ctxMenu.value = null
}

function createFromMenu(kind: 'todo' | 'note') {
  if (!ctxMenu.value) return
  const date = ctxMenu.value.key
  ctxMenu.value = null
  store.requestCreate(date, kind)
}
</script>

<template>
  <div class="calendar-wrap">
    <div ref="scroller" class="cal-scroll" @scroll.passive="onScroll">
      <section v-for="page in pages" :key="page.key" class="month-page" :data-month="page.key">
        <div class="grid7 wk-row">
          <div v-for="w in WEEKDAYS" :key="w" class="wk">{{ w }}</div>
        </div>
        <div class="grid7 days">
          <template v-for="week in page.weeks" :key="week[0].key">
            <button
              v-for="c in week"
              :key="c.key"
              type="button"
              class="day"
              :class="c.classes"
              :data-date="c.key"
              @click="onCellClick(c.key, c.inMonth)"
              @contextmenu="openCtxMenu($event, c.key, c.inMonth)"
            >
              <span class="dnum">{{ c.day }}</span>
              <span
                v-if="c.todos > 0 && c.todoDone === c.todos"
                class="crown"
                :class="{ emoji: doneIcon !== 'crown' }"
                title="待办全部完成"
              >
                <svg v-if="doneIcon === 'crown'" viewBox="0 0 24 24" width="20" height="20" aria-hidden="true">
                  <path
                    d="M5.5 16.5L3.8 8l4.7 3.2L12 5.7l3.5 5.5 4.7-3.2-1.7 8.5z"
                    fill="#ffe7a8"
                    stroke="#d9a23f"
                    stroke-width="1.5"
                    stroke-linejoin="round"
                    stroke-linecap="round"
                  />
                  <circle cx="3.8" cy="7" r="1.1" fill="#d9a23f" />
                  <circle cx="12" cy="4.6" r="1.2" fill="#d9a23f" />
                  <circle cx="20.2" cy="7" r="1.1" fill="#d9a23f" />
                  <path d="M5.5 19h13" stroke="#d9a23f" stroke-width="1.5" stroke-linecap="round" />
                </svg>
                <template v-else-if="doneIcon === 'hundred'">
                  <svg
                    v-if="isWindows"
                    viewBox="0 0 24 24"
                    width="18"
                    height="18"
                    aria-hidden="true"
                  >
                    <text
                      x="12"
                      y="13.5"
                      text-anchor="middle"
                      font-family="Arial, 'Microsoft YaHei', sans-serif"
                      font-size="12.5"
                      font-weight="900"
                      fill="#e05252"
                    >100</text>
                    <path
                      d="M4 16.5h16M4 19.6h16"
                      stroke="#e05252"
                      stroke-width="1.8"
                      stroke-linecap="round"
                    />
                  </svg>
                  <span v-else class="done-emoji">💯</span>
                </template>
                <template v-else>
                  <svg
                    v-if="isWindows"
                    viewBox="0 0 24 24"
                    width="18"
                    height="18"
                    aria-hidden="true"
                  >
                    <circle cx="12" cy="12" r="4.2" fill="#ffd761" stroke="#e0a323" stroke-width="1.4" />
                    <path
                      d="M12 3.2v2.4M12 18.4v2.4M3.2 12h2.4M18.4 12h2.4M5.8 5.8l1.7 1.7M16.5 16.5l1.7 1.7M18.2 5.8l-1.7 1.7M7.5 16.5l-1.7 1.7"
                      stroke="#e0a323"
                      stroke-width="1.7"
                      stroke-linecap="round"
                    />
                  </svg>
                  <span v-else class="done-emoji">☀️</span>
                </template>
              </span>
              <span v-if="c.label" class="hname">{{ c.label }}</span>
              <span v-else-if="c.subLabel" class="lunar" :class="{ fest: c.subHighlight }">{{ c.subLabel }}</span>
              <span v-if="c.todos > c.todoDone || c.notes > 0" class="dots">
                <template v-if="c.todos > c.todoDone">
                  <span
                    v-if="c.todoDone > 0"
                    class="cnt todo frac"
                    :title="`待办已完成 ${c.todoDone}/${c.todos}`"
                  >{{ c.todoDone }}/{{ c.todos }}</span>
                  <span v-else class="cnt todo" :title="`待办 ${c.todos} 条`">{{ c.todos }}</span>
                </template>
                <span v-if="c.notes > 0" class="cnt note" :title="`备注 ${c.notes} 条`">{{ c.notes }}</span>
              </span>
            </button>
          </template>
        </div>
      </section>
    </div>
    <div class="legend">
      <span><i class="lg lg-holiday"></i>法定假日</span>
      <span><i class="lg lg-work"></i>调休补班</span>
      <span><i class="lg lg-week"></i>周末</span>
      <span><i class="lg lg-today"></i>今天</span>
      <span><i class="lg lg-todo"></i>待办</span>
      <span><i class="lg lg-note"></i>备注</span>
    </div>

    <template v-if="ctxMenu">
      <div class="ctx-mask" @click="closeCtxMenu" @contextmenu.prevent="closeCtxMenu"></div>
      <div class="ctx-menu" :style="{ left: ctxMenu.x + 'px', top: ctxMenu.y + 'px' }">
        <button type="button" class="ctx-item" @click="createFromMenu('todo')">
          <span class="ctx-dot todo"></span>新增待办
        </button>
        <button type="button" class="ctx-item" @click="createFromMenu('note')">
          <span class="ctx-dot note"></span>新增备注
        </button>
      </div>
    </template>
  </div>
</template>

<style scoped>
.calendar-wrap {
  display: flex;
  flex-direction: column;
  min-height: 0;
  height: 100%;
  overflow: hidden;
}
.cal-scroll {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  scroll-snap-type: y mandatory;
  scrollbar-width: none;
  overscroll-behavior: contain;
}
.cal-scroll::-webkit-scrollbar {
  display: none;
}
.month-page {
  height: 100%;
  min-height: 0;
  flex: none;
  display: flex;
  flex-direction: column;
  scroll-snap-align: start;
  scroll-snap-stop: always;
  overflow: hidden;
}
.grid7 {
  display: grid;
  grid-template-columns: repeat(7, 1fr);
  gap: 6px;
}
.wk {
  font-size: var(--fs-cal-wk);
  color: #8f8c82;
  font-weight: 600;
  text-align: center;
  padding: 4px 0;
}
.days {
  grid-template-rows: repeat(6, minmax(0, 1fr));
  flex: 1;
  min-height: 0;
}
.day {
  position: relative;
  min-height: 0;
  border-radius: 12px;
  display: flex;
  align-items: flex-start;
  justify-content: flex-start;
  padding: 7px 9px;
  font-size: var(--fs-cal-day);
  font-weight: 500;
  background: #fff;
  border: 1px solid transparent;
  color: #3f3f38;
  text-align: left;
}
.dnum {
  font-weight: 600;
}
.day:hover {
  border-color: #e7f4ec;
}
.day.out,
.day.out:hover {
  background: transparent;
  border-color: transparent;
  color: #d3cdc0;
  font-weight: 500;
  cursor: default;
}
.day.today {
  background: var(--mint);
  color: var(--mint-ink);
  font-weight: 700;
  border-color: #b8e2cc;
}
.day.selected {
  outline: none;
  box-shadow: inset 0 0 0 2px var(--mint-deep);
}
.day:focus-visible {
  outline: none;
  box-shadow: inset 0 0 0 2px var(--mint-deep);
}
.day.weekend {
  background: #fff3f3;
  border-color: #ffe0e0;
  color: #cc5f5f;
  font-weight: 600;
}
.day.holiday {
  background: var(--holiday-bg);
  border-color: var(--holiday-line);
  color: var(--holiday-ink);
  font-weight: 600;
}
.day.workday {
  background: var(--work-bg);
  border-color: var(--work-line);
  color: var(--work-ink);
  font-weight: 600;
}
.hname {
  position: absolute;
  left: 9px;
  bottom: 6px;
  font-size: var(--fs-cal-sub);
  font-weight: 600;
  color: #d97a7a;
}
.workday .hname {
  color: #b47c1b;
}
.lunar {
  position: absolute;
  left: 9px;
  bottom: 6px;
  font-size: var(--fs-cal-sub);
  color: #8f897c;
  font-weight: 500;
  max-width: calc(100% - 18px);
  overflow: hidden;
  white-space: nowrap;
}
.lunar.fest {
  color: #c9684a;
  font-weight: 700;
}
.weekend .lunar {
  color: #c48787;
  font-weight: 600;
}
.weekend .lunar.fest {
  color: #c05f4a;
  font-weight: 700;
}
.dots {
  position: absolute;
  right: 6px;
  bottom: 6px;
  display: flex;
  flex-direction: column;
  align-items: flex-end;
  gap: 2px;
}
.dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--mint-deep);
}
.cnt {
  width: 18px;
  height: 18px;
  min-width: 18px;
  padding: 0;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: 10px;
  line-height: 1;
  background: #fff;
  color: var(--mint-ink);
  border-radius: 50%;
  font-weight: 700;
  border: 1px solid #bfe7d1;
  flex: none;
}
.cnt.todo {
  background: #ecf5d8;
  color: #557426;
  border-color: #c9dfa1;
}
.cnt.todo.frac {
  width: auto;
  min-width: 18px;
  padding: 0 4px;
  border-radius: 99px;
  font-size: 9px;
}
.cnt.todo.done {
  background: #f3f8ea;
  color: #86a85c;
  border-color: #d6e5be;
  font-size: 11px;
}
.crown {
  position: absolute;
  right: 4px;
  top: 3px;
  line-height: 0;
  transform: rotate(18deg);
  pointer-events: none;
  filter: drop-shadow(0 1px 1px rgba(160, 115, 30, 0.22));
}
.crown.emoji {
  right: 7px;
  top: 5px;
}
.done-emoji {
  display: block;
  font-size: 16px;
  line-height: 1;
}
.cnt.note {
  background: #ffe6cc;
  color: #b35c10;
  border-color: #ffc999;
}
.legend {
  flex: none;
  display: flex;
  align-items: center;
  gap: 16px;
  font-size: var(--fs-small);
  font-weight: 500;
  color: #8f8c82;
  margin-top: 8px;
}
.lg {
  display: inline-block;
  width: 10px;
  height: 10px;
  border-radius: 3px;
  margin-right: 5px;
  vertical-align: -1px;
}
.lg-holiday {
  background: #ffd9d9;
}
.lg-work {
  background: var(--work-bg);
  border: 1px solid var(--work-line);
}
.lg-week {
  background: #e88585;
  border-radius: 50%;
}
.lg-today {
  background: var(--mint);
  border: 1px solid #b8e2cc;
}
.lg-todo {
  background: #7fa650;
  border-radius: 50%;
}
.lg-note {
  background: #f29b4b;
  border-radius: 50%;
}
.ctx-mask {
  position: fixed;
  inset: 0;
  z-index: 88;
}
.ctx-menu {
  position: fixed;
  z-index: 89;
  width: 140px;
  background: #fff;
  border: 1px solid var(--line);
  border-radius: 12px;
  box-shadow: var(--shadow);
  padding: 6px;
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.ctx-item {
  display: flex;
  align-items: center;
  gap: 8px;
  border: none;
  background: transparent;
  border-radius: 8px;
  padding: 8px 10px;
  font-family: inherit;
  font-size: var(--fs-small);
  color: var(--ink);
  cursor: pointer;
  text-align: left;
}
.ctx-item:hover {
  background: #f4faf6;
}
.ctx-dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  flex: none;
}
.ctx-dot.todo {
  background: #7fa650;
}
.ctx-dot.note {
  background: #f29b4b;
}
.src {
  margin-left: auto;
  color: #c9c3b6;
}
</style>
