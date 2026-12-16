<script setup lang="ts">
import { nextTick, ref } from 'vue'
import { pad2 } from '../lib/date'

const HOURS = Array.from({ length: 24 }, (_, i) => pad2(i))
const MINUTES = Array.from({ length: 60 }, (_, i) => pad2(i))
const ITEM_H = 34

const props = withDefaults(
  defineProps<{ modelValue: string | null; allowEmpty?: boolean }>(),
  { allowEmpty: false },
)
const emit = defineEmits<{ (e: 'update:modelValue', v: string | null): void }>()

const open = ref(false)
const hourList = ref<HTMLElement | null>(null)
const minuteList = ref<HTMLElement | null>(null)

function parts(): { h: string; m: string } {
  if (!props.modelValue) return { h: '', m: '' }
  const [h, m] = props.modelValue.split(':')
  return { h: h ?? '00', m: m ?? '00' }
}

async function toggle() {
  open.value = !open.value
  if (!open.value) return
  const { h, m } = parts()
  const now = new Date()
  const targetH = h || pad2(now.getHours())
  const targetM = m || pad2(now.getMinutes())
  await nextTick()
  if (hourList.value) {
    const idx = HOURS.indexOf(targetH)
    hourList.value.scrollTop = Math.max(0, idx) * ITEM_H
  }
  if (minuteList.value) {
    const idx = MINUTES.indexOf(targetM)
    minuteList.value.scrollTop = Math.max(0, idx) * ITEM_H
  }
}

function pickHour(h: string) {
  const { m } = parts()
  const now = new Date()
  const minute = m || pad2(now.getMinutes())
  emit('update:modelValue', `${h}:${minute}`)
}

function pickMinute(m: string) {
  const { h } = parts()
  const now = new Date()
  const hour = h || pad2(now.getHours())
  emit('update:modelValue', `${hour}:${m}`)
}

function clear() {
  emit('update:modelValue', null)
  open.value = false
}
</script>

<template>
  <div class="tp">
    <button type="button" class="tp-display" @click="toggle">
      <span>{{ modelValue || '不设置' }}</span>
      <span class="tp-arrow">▾</span>
    </button>
    <template v-if="open">
      <div class="tp-backdrop" @click="open = false"></div>
      <div class="tp-pop">
        <div class="tp-cols">
          <div ref="hourList" class="tp-col">
            <button
              v-for="h in HOURS"
              :key="h"
              type="button"
              class="tp-item"
              :class="{ sel: parts().h === h }"
              @click="pickHour(h)"
            >
              {{ h }}
            </button>
          </div>
          <span class="tp-sep">:</span>
          <div ref="minuteList" class="tp-col">
            <button
              v-for="m in MINUTES"
              :key="m"
              type="button"
              class="tp-item"
              :class="{ sel: parts().m === m }"
              @click="pickMinute(m)"
            >
              {{ m }}
            </button>
          </div>
        </div>
        <div class="tp-foot">
          <button v-if="allowEmpty" type="button" class="tp-link" @click="clear">不设置</button>
          <button type="button" class="tp-link" @click="open = false">完成</button>
        </div>
      </div>
    </template>
  </div>
</template>

<style scoped>
.tp {
  position: relative;
  width: 100%;
}
.tp-display {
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
.tp-display:hover {
  border-color: var(--mint-deep);
}
.tp-arrow {
  font-size: 10px;
  color: var(--muted);
}
.tp-backdrop {
  position: fixed;
  inset: 0;
  z-index: 1;
}
.tp-pop {
  position: absolute;
  left: 0;
  top: calc(100% + 6px);
  z-index: 2;
  background: #fff;
  border: 1px solid var(--line);
  border-radius: 14px;
  box-shadow: var(--shadow);
  padding: 8px;
  width: 148px;
}
.tp-cols {
  display: flex;
  align-items: center;
  gap: 2px;
}
.tp-col {
  width: 62px;
  height: 204px;
  overflow-y: auto;
  scroll-snap-type: y mandatory;
  scrollbar-width: none;
  mask-image: linear-gradient(to bottom, transparent, #000 14%, #000 86%, transparent);
  -webkit-mask-image: linear-gradient(to bottom, transparent, #000 14%, #000 86%, transparent);
}
.tp-col::before,
.tp-col::after {
  content: '';
  display: block;
  height: 85px;
}
.tp-col::-webkit-scrollbar {
  display: none;
}
.tp-item {
  display: block;
  width: 100%;
  height: 34px;
  line-height: 34px;
  border: none;
  background: transparent;
  font-family: inherit;
  font-size: 14px;
  color: var(--ink);
  scroll-snap-align: center;
  cursor: pointer;
  padding: 0;
  border-radius: 8px;
}
.tp-item:hover {
  background: #f4faf6;
}
.tp-item.sel {
  background: var(--mint);
  color: var(--mint-ink);
  font-weight: 700;
}
.tp-sep {
  font-weight: 700;
  color: var(--muted);
  font-size: 14px;
}
.tp-foot {
  display: flex;
  justify-content: flex-end;
  gap: 10px;
  margin-top: 4px;
  padding-top: 6px;
  border-top: 1px dashed #f3eee4;
}
.tp-link {
  border: none;
  background: transparent;
  font-family: inherit;
  font-size: 12px;
  color: var(--mint-ink);
  padding: 2px 4px;
  cursor: pointer;
}
</style>
