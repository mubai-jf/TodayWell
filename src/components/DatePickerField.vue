<script setup lang="ts">
import { computed, ref } from 'vue'
import { monthGrid } from '../lib/calendar'
import { pad2, parseDateParts, shiftMonth, todayStr } from '../lib/date'

const props = defineProps<{ modelValue: string }>()
const emit = defineEmits<{ (e: 'update:modelValue', v: string): void }>()

const root = ref<HTMLElement | null>(null)
const open = ref(false)
const openUp = ref(false)
const today = todayStr()
const viewYear = ref(parseDateParts(props.modelValue || today).year)
const viewMonth = ref(parseDateParts(props.modelValue || today).month)

function shouldOpenUp(estimatedHeight: number): boolean {
  const rect = root.value?.getBoundingClientRect()
  if (!rect) return false
  const spaceBelow = window.innerHeight - rect.bottom
  const spaceAbove = rect.top
  return spaceBelow < estimatedHeight + 12 && spaceAbove > spaceBelow
}

function toggle() {
  if (!open.value) {
    const parts = parseDateParts(props.modelValue || today)
    viewYear.value = parts.year
    viewMonth.value = parts.month
    openUp.value = shouldOpenUp(300)
  }
  open.value = !open.value
}

function prev() {
  const s = shiftMonth(viewYear.value, viewMonth.value, -1)
  viewYear.value = s.year
  viewMonth.value = s.month
}
function next() {
  const s = shiftMonth(viewYear.value, viewMonth.value, 1)
  viewYear.value = s.year
  viewMonth.value = s.month
}
function pick(d: string) {
  emit('update:modelValue', d)
  open.value = false
}

const cells = computed(() => {
  const ym = `${viewYear.value}-${pad2(viewMonth.value)}`
  return monthGrid(viewYear.value, viewMonth.value)
    .flat()
    .map((key) => ({
      key,
      day: Number(key.slice(8)),
      inMonth: key.slice(0, 7) === ym,
      selected: key === props.modelValue,
      today: key === today,
    }))
})
</script>

<template>
  <div ref="root" class="dp">
    <button type="button" class="dp-display" @click="toggle">
      <span>{{ modelValue || '请选择日期' }}</span>
      <span class="dp-arrow">▾</span>
    </button>
    <template v-if="open">
      <div class="dp-backdrop" @click="open = false"></div>
      <div class="dp-pop" :class="{ up: openUp }">
        <div class="dp-head">
          <button type="button" class="nav" @click="prev">‹</button>
          <span class="dp-title">{{ viewYear }}年{{ viewMonth }}月</span>
          <button type="button" class="nav" @click="next">›</button>
        </div>
        <div class="dp-grid wk">
          <span v-for="w in ['一', '二', '三', '四', '五', '六', '日']" :key="w">{{ w }}</span>
        </div>
        <div class="dp-grid">
          <button
            v-for="c in cells"
            :key="c.key"
            type="button"
            class="dp-day"
            :class="{ out: !c.inMonth, sel: c.selected, today: c.today }"
            :disabled="!c.inMonth"
            @click="pick(c.key)"
          >
            {{ c.day }}
          </button>
        </div>
        <div class="dp-foot">
          <button type="button" class="dp-link" @click="pick(today)">回到今天</button>
        </div>
      </div>
    </template>
  </div>
</template>

<style scoped>
.dp {
  position: relative;
  width: 100%;
}
.dp-display {
  width: 100%;
  display: flex;
  align-items: center;
  justify-content: space-between;
  border: 1px solid #ede7da;
  background: #fffdf9;
  border-radius: 10px;
  padding: 8px 10px;
  font-size: 13px;
  color: #5b584f;
  font-family: inherit;
  text-align: left;
}
.dp-display:hover {
  border-color: var(--mint-deep);
}
.dp-arrow {
  font-size: 10px;
  color: var(--muted);
}
.dp-backdrop {
  position: fixed;
  inset: 0;
  z-index: 1;
}
.dp-pop {
  position: absolute;
  left: 0;
  top: calc(100% + 6px);
  max-height: calc(100vh - 16px);
  overflow-y: auto;
  z-index: 2;
  width: 252px;
  background: #fff;
  border: 1px solid var(--line);
  border-radius: 14px;
  box-shadow: var(--shadow);
  padding: 10px;
}
.dp-pop.up {
  top: auto;
  bottom: calc(100% + 6px);
}
.dp-head {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 6px;
}
.dp-title {
  font-size: 13px;
  font-weight: 600;
  color: var(--ink);
}
.nav {
  width: 24px;
  height: 24px;
  border-radius: 50%;
  border: 1px solid var(--line);
  background: #fff;
  color: #8d8a80;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  padding: 0;
  font-size: 13px;
}
.dp-grid {
  display: grid;
  grid-template-columns: repeat(7, 1fr);
  gap: 2px;
}
.dp-grid.wk span {
  text-align: center;
  font-size: 11px;
  color: var(--muted);
  padding: 3px 0;
}
.dp-day {
  height: 30px;
  border: none;
  background: transparent;
  border-radius: 8px;
  font-size: 12px;
  color: var(--ink);
  font-family: inherit;
  padding: 0;
}
.dp-day:hover:not(:disabled) {
  background: #f4faf6;
}
.dp-day.out {
  color: #dad5ca;
  cursor: default;
}
.dp-day.today {
  background: var(--mint);
  color: var(--mint-ink);
  font-weight: 600;
}
.dp-day.sel {
  outline: 2px solid var(--mint-deep);
  outline-offset: -2px;
  font-weight: 600;
}
.dp-foot {
  display: flex;
  justify-content: flex-end;
  margin-top: 4px;
  padding-top: 6px;
  border-top: 1px dashed #f3eee4;
}
.dp-link {
  border: none;
  background: transparent;
  font-size: 12px;
  color: var(--mint-ink);
  padding: 2px 4px;
  font-family: inherit;
}
</style>
