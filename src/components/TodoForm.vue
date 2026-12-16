<script setup lang="ts">
import { ref } from 'vue'
import type { Entry } from '../types'
import { useEntriesStore } from '../stores/entries'
import { pad2 } from '../lib/date'

const props = defineProps<{ entry?: Entry | null; date: string }>()
const emit = defineEmits<{
  (e: 'close'): void
  (e: 'saved', info: { entry: Entry; created: boolean }): void
}>()
const store = useEntriesStore()

function defaultReminderInput(dateStr: string): string {
  return `${dateStr}T09:00`
}

function toLocalInput(ms: number): string {
  const d = new Date(ms)
  return `${d.getFullYear()}-${pad2(d.getMonth() + 1)}-${pad2(d.getDate())}T${pad2(d.getHours())}:${pad2(d.getMinutes())}`
}

const title = ref(props.entry?.title ?? '')
const date = ref(props.entry?.date ?? props.date)
const time = ref(props.entry?.time ?? '')
const reminderOn = ref(props.entry ? props.entry.reminder_at !== null : false)
const reminderLocal = ref(
  props.entry?.reminder_at != null
    ? toLocalInput(props.entry.reminder_at)
    : defaultReminderInput(props.date),
)
const error = ref('')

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
  let reminderAt: number | null = null
  if (reminderOn.value) {
    if (!reminderLocal.value) {
      error.value = '请选择提醒时间'
      return
    }
    reminderAt = new Date(reminderLocal.value).getTime()
    if (Number.isNaN(reminderAt)) {
      error.value = '提醒时间格式不正确'
      return
    }
  }
  error.value = ''
  if (props.entry) {
    const saved = await store.update(props.entry.id, {
      date: date.value,
      time: time.value || null,
      title: t,
      reminder_at: reminderAt,
    })
    emit('saved', { entry: saved, created: false })
  } else {
    const saved = await store.create({
      kind: 'todo',
      date: date.value,
      time: time.value || null,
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
        <label class="field">
          <span>完成日期</span>
          <input v-model="date" class="input" type="date" />
        </label>
        <label class="field">
          <span>完成时刻（可选）</span>
          <input v-model="time" class="input" type="time" />
        </label>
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
            @click="reminderOn = !reminderOn"
          ></button>
          <input
            v-if="reminderOn"
            v-model="reminderLocal"
            class="input"
            type="datetime-local"
          />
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
  width: 440px;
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
}
.rem-row {
  display: flex;
  align-items: center;
  gap: 8px;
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
