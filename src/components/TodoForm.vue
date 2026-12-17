<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue'
import type { Entry, EntryPatch } from '../types'
import { useEntriesStore } from '../stores/entries'
import { pad2 } from '../lib/date'
import DatePickerField from './DatePickerField.vue'
import TimePickerField from './TimePickerField.vue'
import ConfirmDialog from './ConfirmDialog.vue'

const props = defineProps<{ entry?: Entry | null; date: string }>()
const emit = defineEmits<{
  (e: 'close'): void
  (e: 'saved', info: { entry: Entry; created: boolean }): void
}>()
const store = useEntriesStore()
const modKey = navigator.userAgent.includes('Mac') ? '⌘' : 'Ctrl'

function defaultReminderMs(dateStr: string): number {
  const [y, m, d] = dateStr.split('-').map(Number)
  return new Date(y, m - 1, d, 9, 0, 0, 0).getTime()
}

function toLocalParts(ms: number): { date: string; time: string } {
  const d = new Date(ms)
  return {
    date: `${d.getFullYear()}-${pad2(d.getMonth() + 1)}-${pad2(d.getDate())}`,
    time: `${pad2(d.getHours())}:${pad2(d.getMinutes())}`,
  }
}

function currentTime(): string {
  const now = new Date()
  return `${pad2(now.getHours())}:${pad2(now.getMinutes())}`
}

const title = ref(props.entry?.title ?? '')
const date = ref(props.entry?.date ?? props.date)
const time = ref<string | null>(props.entry ? (props.entry.time ?? null) : null)

const reminderOn = ref(props.entry ? props.entry.reminder_at !== null : false)
const initialReminder = props.entry?.reminder_at != null
  ? toLocalParts(props.entry.reminder_at)
  : toLocalParts(defaultReminderMs(props.date))
const reminderDate = ref(initialReminder.date)
const reminderTime = ref(initialReminder.time)

const error = ref('')
const reminderTouched = ref(false)
const titleEl = ref<HTMLTextAreaElement | null>(null)

function onTitleKeydown(e: KeyboardEvent) {
  if (e.isComposing || e.repeat) return
  if (e.key === 'Enter' && (e.shiftKey || e.metaKey || e.ctrlKey)) {
    e.preventDefault()
    void save()
  } else if (e.key === 'Escape') {
    e.preventDefault()
    emit('close')
  }
}

onMounted(() => {
  titleEl.value?.focus()
})

const doneAtLabel = computed(() => {
  const ms = props.entry?.done_at
  if (!ms) return ''
  const d = new Date(ms)
  return `${d.getFullYear()}-${pad2(d.getMonth() + 1)}-${pad2(d.getDate())} ${pad2(d.getHours())}:${pad2(d.getMinutes())}`
})

watch([reminderDate, reminderTime], () => {
  reminderTouched.value = true
})

function toggleReminder() {
  const turningOn = !reminderOn.value
  reminderOn.value = turningOn
  reminderTouched.value = true
  if (turningOn) {
    reminderDate.value = date.value
    reminderTime.value = time.value ?? currentTime()
  }
}

async function save() {
  const t = title.value.trim()
  if (!t) {
    error.value = '请填写待办内容'
    return
  }
  if (!date.value) {
    error.value = '请选择计划完成日期'
    return
  }
  let reminderAt: number | null = null
  if (reminderOn.value) {
    if (!reminderDate.value) {
      error.value = '请选择提醒日期'
      return
    }
    const [ry, rm, rd] = reminderDate.value.split('-').map(Number)
    const [hh, mm] = (reminderTime.value || '09:00').split(':').map(Number)
    reminderAt = new Date(ry, rm - 1, rd, hh || 0, mm || 0, 0, 0).getTime()
    if (Number.isNaN(reminderAt)) {
      error.value = '提醒时间不正确'
      return
    }
  }
  error.value = ''
  try {
    if (props.entry) {
      const patch: EntryPatch = {
        date: date.value,
        time: time.value,
        title: t,
      }
      if (reminderAt !== props.entry.reminder_at || reminderTouched.value) {
        patch.reminder_at = reminderAt
      }
      const saved = await store.update(props.entry.id, patch)
      emit('saved', { entry: saved, created: false })
    } else {
      const saved = await store.create({
        kind: 'todo',
        date: date.value,
        time: time.value,
        title: t,
        reminder_at: reminderAt,
      })
      emit('saved', { entry: saved, created: true })
    }
    emit('close')
  } catch (e) {
    console.error(e)
    error.value = `保存失败：${e instanceof Error ? e.message : String(e)}`
  }
}

const showDeleteConfirm = ref(false)

function remove() {
  if (!props.entry) return
  showDeleteConfirm.value = true
}

async function confirmRemove() {
  if (!props.entry) return
  showDeleteConfirm.value = false
  await store.remove(props.entry.id)
  emit('close')
}
</script>

<template>
  <div class="modal-mask" @click.self="emit('close')">
    <div class="modal-card">
      <div class="head-row">
        <h3>{{ entry ? '编辑待办' : '新建待办' }}</h3>
        <span class="save-hint">
          <kbd>Shift+Enter</kbd> / <kbd>{{ modKey }}+Enter</kbd> 保存
        </span>
      </div>
      <label class="field">
        <span class="field-label-row">
          <span>内容</span>
          <span class="char-count">{{ title.length }}/200</span>
        </span>
        <textarea
          ref="titleEl"
          v-model="title"
          class="input title-area"
          maxlength="200"
          placeholder="要做什么？"
          @keydown="onTitleKeydown"
        ></textarea>
      </label>
      <div class="row2">
        <div class="field">
          <span>计划完成日期</span>
          <DatePickerField v-model="date" />
        </div>
        <div class="field">
          <span>计划完成时刻（可选）</span>
          <TimePickerField v-model="time" allow-empty />
        </div>
      </div>
      <div v-if="doneAtLabel" class="done-info">
        <span class="done-check">✓</span>
        <span>完成时间：{{ doneAtLabel }}</span>
      </div>
      <div class="field">
        <div class="field-head">
          <span>到点提醒</span>
          <button
            type="button"
            class="switch"
            :class="{ on: reminderOn }"
            role="switch"
            :aria-checked="reminderOn"
            @click="toggleReminder"
          ></button>
        </div>
        <div v-if="reminderOn" class="row2 rem-row2">
          <div class="field inner-field">
            <span>提醒日期</span>
            <DatePickerField v-model="reminderDate" />
          </div>
          <div class="field inner-field">
            <span>提醒时间</span>
            <TimePickerField v-model="reminderTime" />
          </div>
        </div>
      </div>
      <p v-if="error" class="error">{{ error }}</p>
      <div class="btnrow">
        <button v-if="entry" type="button" class="pill ghost danger" @click="remove">删除</button>
        <span style="flex: 1"></span>
        <button type="button" class="pill ghost" @click="emit('close')">取消</button>
        <button type="button" class="pill p-todo" @click="save">保存</button>
      </div>
    </div>
    <ConfirmDialog
      v-if="showDeleteConfirm"
      message="确定删除这条待办吗？"
      confirm-text="删除"
      @confirm="confirmRemove"
      @cancel="showDeleteConfirm = false"
    />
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
.head-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 14px;
}
.head-row h3 {
  margin: 0;
}
.save-hint {
  display: inline-flex;
  align-items: center;
  gap: 4px;
  font-size: 11px;
  color: #b3ac9d;
  white-space: nowrap;
}
.save-hint kbd {
  font-family: inherit;
  font-size: 10px;
  color: #8d8a80;
  background: #fffaf1;
  border: 1px solid #f2ece0;
  border-radius: 5px;
  padding: 1px 5px;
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
.field > .field-label-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 4px;
}
.char-count {
  font-size: 11px;
  color: #c0baad;
}
.done-info {
  display: flex;
  align-items: center;
  gap: 6px;
  font-size: 12px;
  color: var(--mint-ink);
  background: #eef8f2;
  border: 1px solid #d2ecdf;
  border-radius: 10px;
  padding: 7px 10px;
  margin-bottom: 12px;
}
.done-check {
  width: 16px;
  height: 16px;
  border-radius: 50%;
  background: var(--mint-deep);
  color: #fff;
  font-size: 10px;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  flex: none;
}
.title-area {
  min-height: 64px;
  line-height: 1.6;
  resize: vertical;
  white-space: pre-wrap;
  font-family: inherit;
}
.row2 {
  display: flex;
  gap: 10px;
}
.row2 .field {
  flex: 1;
  min-width: 0;
}
.field-head {
  display: flex;
  align-items: center;
  justify-content: flex-start;
  gap: 8px;
  margin-bottom: 4px;
}
.field-head > span {
  font-size: 12px;
  color: var(--muted);
}
.rem-row2 {
  margin-top: 4px;
}
.inner-field {
  margin-bottom: 0;
}
.inner-field > span {
  font-size: 11px;
  color: var(--muted);
  margin-bottom: 3px;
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
