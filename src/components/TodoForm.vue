<script setup lang="ts">
import { ref } from 'vue'
import type { Entry } from '../types'
import { useEntriesStore } from '../stores/entries'
import { pad2 } from '../lib/date'
import DatePickerField from './DatePickerField.vue'

const props = defineProps<{ entry?: Entry | null; date: string }>()
const emit = defineEmits<{
  (e: 'close'): void
  (e: 'saved', info: { entry: Entry; created: boolean }): void
}>()
const store = useEntriesStore()

const HOURS = Array.from({ length: 24 }, (_, i) => pad2(i))
const MINUTES = Array.from({ length: 60 }, (_, i) => pad2(i))

function defaultReminderMs(dateStr: string): number {
  const [y, m, d] = dateStr.split('-').map(Number)
  return new Date(y, m - 1, d, 9, 0, 0, 0).getTime()
}

function toLocalParts(ms: number): { date: string; h: string; m: string } {
  const d = new Date(ms)
  return {
    date: `${d.getFullYear()}-${pad2(d.getMonth() + 1)}-${pad2(d.getDate())}`,
    h: pad2(d.getHours()),
    m: pad2(d.getMinutes()),
  }
}

const title = ref(props.entry?.title ?? '')
const date = ref(props.entry?.date ?? props.date)
const initialTime = (props.entry?.time ?? '').split(':')
const timeHour = ref(initialTime[0] ?? '')
const timeMinute = ref(initialTime[1] ?? '')

const reminderOn = ref(props.entry ? props.entry.reminder_at !== null : false)
const initialReminder = props.entry?.reminder_at != null
  ? toLocalParts(props.entry.reminder_at)
  : toLocalParts(defaultReminderMs(props.date))
const reminderDate = ref(initialReminder.date)
const reminderHour = ref(initialReminder.h)
const reminderMinute = ref(initialReminder.m)

const error = ref('')

function onTimeHourChange() {
  if (timeHour.value && !timeMinute.value) timeMinute.value = '00'
}

function toggleReminder() {
  const turningOn = !reminderOn.value
  reminderOn.value = turningOn
  if (turningOn) {
    reminderDate.value = date.value
    if (timeHour.value) {
      reminderHour.value = timeHour.value
      reminderMinute.value = timeMinute.value || '00'
    } else {
      reminderHour.value = '09'
      reminderMinute.value = '00'
    }
  }
}

async function save() {
  const t = title.value.trim()
  if (!t) {
    error.value = '请填写待办标题'
    return
  }
  if (!date.value) {
    error.value = '请选择完成日期'
    return
  }
  const time = timeHour.value ? `${timeHour.value}:${timeMinute.value || '00'}` : null
  let reminderAt: number | null = null
  if (reminderOn.value) {
    if (!reminderDate.value) {
      error.value = '请选择提醒日期'
      return
    }
    const [ry, rm, rd] = reminderDate.value.split('-').map(Number)
    const hh = Number(reminderHour.value || '09')
    const mm = Number(reminderMinute.value || '00')
    reminderAt = new Date(ry, rm - 1, rd, hh, mm, 0, 0).getTime()
    if (Number.isNaN(reminderAt)) {
      error.value = '提醒时间不正确'
      return
    }
  }
  error.value = ''
  if (props.entry) {
    const saved = await store.update(props.entry.id, {
      date: date.value,
      time,
      title: t,
      reminder_at: reminderAt,
    })
    emit('saved', { entry: saved, created: false })
  } else {
    const saved = await store.create({
      kind: 'todo',
      date: date.value,
      time,
      title: t,
      reminder_at: reminderAt,
    })
    emit('saved', { entry: saved, created: true })
  }
  emit('close')
}

async function remove() {
  if (!props.entry) return
  if (!confirm('确定删除这条待办吗？')) return
  await store.remove(props.entry.id)
  emit('close')
}
</script>

<template>
  <div class="modal-mask" @click.self="emit('close')">
    <div class="modal-card">
      <h3>{{ entry ? '编辑待办' : '新建待办' }}</h3>
      <label class="field">
        <span>标题</span>
        <input v-model="title" class="input" type="text" placeholder="要做什么？" autofocus />
      </label>
      <div class="row2">
        <div class="field">
          <span>完成日期</span>
          <DatePickerField v-model="date" />
        </div>
        <div class="field">
          <span>完成时刻（可选）</span>
          <div class="time-row">
            <select v-model="timeHour" class="input time-select" @change="onTimeHourChange">
              <option value="">不设置</option>
              <option v-for="h in HOURS" :key="h" :value="h">{{ h }}</option>
            </select>
            <span class="colon">:</span>
            <select v-model="timeMinute" class="input time-select" :disabled="!timeHour">
              <option v-if="!timeHour" value="">--</option>
              <option v-for="m in MINUTES" :key="m" :value="m">{{ m }}</option>
            </select>
          </div>
        </div>
      </div>
      <div class="field">
        <span>到点提醒</span>
        <div class="rem-row">
          <button
            type="button"
            class="switch"
            :class="{ on: reminderOn }"
            role="switch"
            :aria-checked="reminderOn"
            @click="toggleReminder"
          ></button>
          <template v-if="reminderOn">
            <div class="rem-date"><DatePickerField v-model="reminderDate" /></div>
            <select v-model="reminderHour" class="input time-select">
              <option v-for="h in HOURS" :key="h" :value="h">{{ h }}</option>
            </select>
            <span class="colon">:</span>
            <select v-model="reminderMinute" class="input time-select">
              <option v-for="m in MINUTES" :key="m" :value="m">{{ m }}</option>
            </select>
          </template>
          <span v-else class="muted">关闭</span>
        </div>
      </div>
      <p v-if="error" class="error">{{ error }}</p>
      <div class="btnrow">
        <button v-if="entry" type="button" class="pill ghost danger" @click="remove">删除</button>
        <span style="flex: 1"></span>
        <button type="button" class="pill ghost" @click="emit('close')">取消</button>
        <button type="button" class="pill mint" @click="save">保存</button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.modal-mask {
  position: fixed;
  inset: 0;
  background: rgba(74, 74, 66, 0.18);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 50;
  padding: 24px;
}
.modal-card {
  width: 460px;
  max-width: 100%;
  background: #fff;
  border: 1px solid var(--line);
  border-radius: 16px;
  box-shadow: var(--shadow);
  padding: 18px 20px;
}
h3 {
  font-size: 15px;
  margin: 0 0 14px;
}
.field {
  display: block;
  margin-bottom: 12px;
  font-size: 12px;
  color: var(--muted);
}
.field > span {
  display: block;
  margin-bottom: 4px;
}
.input {
  width: 100%;
  border: 1px solid #ede7da;
  background: #fffdf9;
  border-radius: 10px;
  padding: 8px 10px;
  font-size: 13px;
  color: #5b584f;
  font-family: inherit;
  outline: none;
}
.input:focus {
  border-color: var(--mint-deep);
}
.row2 {
  display: flex;
  gap: 10px;
}
.row2 .field {
  flex: 1;
  min-width: 0;
}
.time-row {
  display: flex;
  align-items: center;
  gap: 4px;
}
.time-select {
  width: auto;
  min-width: 62px;
  padding: 8px 6px;
  text-align: center;
  appearance: none;
  -webkit-appearance: none;
  cursor: pointer;
}
.time-select:disabled {
  color: #c6c1b6;
  cursor: default;
}
.colon {
  color: var(--muted);
  font-size: 13px;
}
.rem-row {
  display: flex;
  align-items: center;
  gap: 6px;
  flex-wrap: wrap;
}
.rem-date {
  width: 132px;
}
.switch {
  width: 38px;
  height: 22px;
  border-radius: 99px;
  background: #e4ded2;
  border: none;
  position: relative;
  flex: none;
  transition: background 0.15s;
  padding: 0;
}
.switch::after {
  content: '';
  position: absolute;
  left: 2px;
  top: 2px;
  width: 18px;
  height: 18px;
  border-radius: 50%;
  background: #fff;
  transition: left 0.15s;
}
.switch.on {
  background: var(--mint-deep);
}
.switch.on::after {
  left: 18px;
}
.muted {
  font-size: 12px;
  color: var(--muted);
}
.error {
  color: #c46a6a;
  font-size: 12px;
  margin: 4px 0 0;
}
.btnrow {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
  margin-top: 14px;
  align-items: center;
}
.btnrow .pill {
  padding: 7px 14px;
  font-size: 13px;
}
.danger {
  color: #c46a6a;
}
</style>
