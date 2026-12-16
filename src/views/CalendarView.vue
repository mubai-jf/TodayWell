<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'
import { useEntriesStore } from '../stores/entries'
import { countByDate, monthGrid } from '../lib/calendar'
import { dayMark } from '../lib/holidays'
import { pad2 } from '../lib/date'

const store = useEntriesStore()
const WEEKDAYS = ['一', '二', '三', '四', '五', '六', '日']

const root = ref<HTMLElement | null>(null)
let wheelAccumY = 0
let lastSwitchAt = 0

function onWheel(e: WheelEvent) {
  if (Math.abs(e.deltaY) < Math.abs(e.deltaX)) return
  if (Math.abs(e.deltaY) < 1) return
  e.preventDefault()
  const now = performance.now()
  if (now - lastSwitchAt < 480) {
    wheelAccumY = 0
    return
  }
  wheelAccumY += e.deltaY
  if (Math.abs(wheelAccumY) >= 40) {
    if (wheelAccumY > 0) void store.nextMonth()
    else void store.prevMonth()
    wheelAccumY = 0
    lastSwitchAt = now
  }
}

onMounted(() => {
  root.value?.addEventListener('wheel', onWheel, { passive: false })
})
onBeforeUnmount(() => {
  root.value?.removeEventListener('wheel', onWheel)
})

const currentYm = computed(() => `${store.viewYear}-${pad2(store.viewMonth)}`)
const weeks = computed(() => monthGrid(store.viewYear, store.viewMonth))
const counts = computed(() => countByDate(store.monthEntries))

function prevDate(dateStr: string): string {
  const [y, m, d] = dateStr.split('-').map(Number)
  const dt = new Date(y, m - 1, d - 1)
  return `${dt.getFullYear()}-${pad2(dt.getMonth() + 1)}-${pad2(dt.getDate())}`
}

const cells = computed(() =>
  weeks.value.map((week) =>
    week.map((key) => {
      const inMonth = key.slice(0, 7) === currentYm.value
      const mark = dayMark(key)
      let label = ''
      if (mark.type === 'holiday') {
        const pm = dayMark(prevDate(key))
        label = pm.type === 'holiday' && pm.name === mark.name ? '休' : mark.name
      } else if (mark.type === 'workday') {
        label = '班'
      }
      const count = counts.value[key] ?? 0
      return {
        key,
        day: Number(key.slice(8)),
        inMonth,
        mark,
        label,
        count,
        classes: {
          out: !inMonth,
          today: key === store.today,
          selected: key === store.selectedDate,
          weekend: mark.type === 'weekend',
          holiday: mark.type === 'holiday',
          workday: mark.type === 'workday',
        },
      }
    }),
  ),
)

function onCellClick(key: string, inMonth: boolean) {
  if (!inMonth) return
  void store.selectDate(key)
}
</script>

<template>
  <div ref="root" class="calendar-wrap">
    <div class="grid7 wk-row">
      <div v-for="w in WEEKDAYS" :key="w" class="wk">{{ w }}</div>
    </div>
    <div class="grid7 days">
      <template v-for="week in cells" :key="week[0].key">
        <button
          v-for="c in week"
          :key="c.key"
          type="button"
          class="day"
          :class="c.classes"
          :data-date="c.key"
          @click="onCellClick(c.key, c.inMonth)"
        >
          <span class="dnum">{{ c.day }}</span>
          <span v-if="c.label" class="hname">{{ c.label }}</span>
          <span v-if="c.count > 0" class="dots">
            <span v-if="c.count > 1" class="cnt">{{ c.count }}</span>
            <span v-else class="dot"></span>
          </span>
        </button>
      </template>
    </div>
    <div class="legend">
      <span><i class="lg lg-holiday"></i>法定假日</span>
      <span><i class="lg lg-work"></i>调休补班</span>
      <span><i class="lg lg-week"></i>周末</span>
      <span><i class="lg lg-today"></i>今天</span>
      <span class="src">2026 年节假日数据来自国务院办公厅通知</span>
    </div>
  </div>
</template>

<style scoped>
.calendar-wrap {
  display: flex;
  flex-direction: column;
}
.grid7 {
  display: grid;
  grid-template-columns: repeat(7, 1fr);
  gap: 6px;
}
.wk {
  font-size: 12px;
  color: var(--muted);
  text-align: center;
  padding: 4px 0;
}
.days {
  grid-template-rows: repeat(6, minmax(58px, 1fr));
  flex: 1;
}
.day {
  position: relative;
  min-height: 58px;
  border-radius: 12px;
  display: flex;
  align-items: flex-start;
  justify-content: flex-start;
  padding: 7px 9px;
  font-size: 14px;
  background: #fff;
  border: 1px solid transparent;
  color: var(--ink);
  text-align: left;
}
.day:hover {
  border-color: #e7f4ec;
}
.day.out {
  background: transparent;
  color: #dad5ca;
  cursor: default;
}
.day.today {
  background: var(--mint);
  color: var(--mint-ink);
  font-weight: 700;
  border-color: #b8e2cc;
}
.day.selected {
  outline: 2px solid var(--mint-deep);
  outline-offset: 1px;
}
.day.weekend {
  color: #d98c8c;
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
  font-size: 10px;
  font-weight: 500;
  color: #e08a8a;
}
.workday .hname {
  color: #c28b2c;
}
.dots {
  position: absolute;
  right: 8px;
  bottom: 8px;
  display: flex;
  gap: 3px;
  align-items: center;
}
.dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  background: var(--mint-deep);
}
.cnt {
  font-size: 10px;
  background: #fff;
  color: var(--mint-ink);
  border-radius: 99px;
  padding: 1px 5px;
  font-weight: 600;
  border: 1px solid #bfe7d1;
}
.legend {
  display: flex;
  align-items: center;
  gap: 16px;
  font-size: 11px;
  color: var(--muted);
  margin-top: 8px;
}
.lg-work {
  background: var(--work-bg);
  border: 1px solid var(--work-line);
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
  background: #f3b9b9;
  border-radius: 50%;
}
.lg-today {
  background: var(--mint);
  border: 1px solid #b8e2cc;
}
.src {
  margin-left: auto;
  color: #c9c3b6;
}
</style>
