<script setup lang="ts">
import { nextTick, onMounted, onUnmounted, ref } from 'vue'
import type { UnlistenFn } from '@tauri-apps/api/event'
import { api, type ReminderFiredItem, type ReminderFiredPayload } from '../api'

const AUTO_HIDE_MS = 5000
const items = ref<ReminderFiredItem[]>([])
const headline = ref('')
const rootEl = ref<HTMLElement | null>(null)
let unlisten: UnlistenFn | undefined
let hideTimer: number | undefined
let hovering = false

async function dismiss() {
  if (hideTimer !== undefined) {
    window.clearTimeout(hideTimer)
    hideTimer = undefined
  }
  hovering = false
  items.value = []
  await api.reminders.dismiss().catch(() => {})
}

function startHideTimer() {
  if (hideTimer !== undefined) window.clearTimeout(hideTimer)
  hideTimer = window.setTimeout(() => {
    void dismiss()
  }, AUTO_HIDE_MS)
}

function onPopupEnter() {
  hovering = true
  if (hideTimer !== undefined) {
    window.clearTimeout(hideTimer)
    hideTimer = undefined
  }
}

function onPopupLeave() {
  hovering = false
  if (items.value.length > 0) startHideTimer()
}

async function present(payload: ReminderFiredPayload) {
  items.value = payload.items
  headline.value = payload.headline
  if (payload.items.length === 0) return
  await nextTick()
  const height = rootEl.value?.offsetHeight ?? 0
  if (height > 0) await api.reminders.show(height).catch(() => {})
  if (!hovering) startHideTimer()
}

function onKeydown(e: KeyboardEvent) {
  if (e.key === 'Escape') void dismiss()
}

onMounted(async () => {
  window.addEventListener('keydown', onKeydown)
  unlisten = await api.reminders.onFired((payload) => {
    void present(payload)
  })
  try {
    const current = await api.reminders.current()
    if (items.value.length === 0 && current.items.length > 0) {
      await present(current)
    }
  } catch {
    /* 忽略读取失败 */
  }
})

onUnmounted(() => {
  window.removeEventListener('keydown', onKeydown)
  unlisten?.()
  if (hideTimer !== undefined) window.clearTimeout(hideTimer)
})
</script>

<template>
  <div ref="rootEl" class="popup" @mouseenter="onPopupEnter" @mouseleave="onPopupLeave">
    <div v-if="items.length > 0" class="reminder-card" role="alert">
      <div class="reminder-top">
        <span class="reminder-icon">
          <svg viewBox="0 0 24 24" width="16" height="16" aria-hidden="true">
            <path
              d="M12 3a5.5 5.5 0 0 0-5.5 5.5v3.2L5 15h14l-1.5-3.3V8.5A5.5 5.5 0 0 0 12 3Z"
              fill="none"
              stroke="#c98a2e"
              stroke-width="1.6"
              stroke-linejoin="round"
            />
            <path
              d="M10 17.5a2 2 0 0 0 4 0"
              fill="none"
              stroke="#c98a2e"
              stroke-width="1.6"
              stroke-linecap="round"
            />
            <path d="M12 1.6v1.2" stroke="#c98a2e" stroke-width="1.6" stroke-linecap="round" />
          </svg>
        </span>
        <span class="reminder-head">{{ headline }}</span>
      </div>
      <ul class="reminder-list">
        <li v-for="item in items" :key="item.id">{{ item.title }}</li>
      </ul>
      <button type="button" class="reminder-ok" @click="dismiss">知道了</button>
    </div>
  </div>
</template>

<style scoped>
.popup {
  padding: 12px;
  box-sizing: border-box;
}
.reminder-card {
  display: flex;
  flex-direction: column;
  max-height: 240px;
  background: #fffdf9;
  border: 1px solid var(--line);
  border-radius: 18px;
  box-shadow: 0 4px 14px rgba(120, 100, 60, 0.16);
  padding: 14px 18px;
  text-align: center;
  box-sizing: border-box;
  animation: popup-in 0.28s cubic-bezier(0.2, 0.8, 0.3, 1);
}
@keyframes popup-in {
  from {
    opacity: 0;
    transform: translateY(10px) scale(0.97);
  }
  to {
    opacity: 1;
    transform: translateY(0) scale(1);
  }
}
.reminder-top {
  display: flex;
  align-items: center;
  justify-content: center;
  gap: 7px;
  margin-bottom: 8px;
  flex: none;
}
.reminder-icon {
  width: 28px;
  height: 28px;
  border-radius: 50%;
  background: #fff3dd;
  display: inline-flex;
  align-items: center;
  justify-content: center;
}
.reminder-head {
  font-size: var(--fs-small);
  font-weight: 700;
  color: #a8732a;
  letter-spacing: 1px;
}
.reminder-list {
  flex: 0 1 auto;
  min-height: 0;
  list-style: none;
  margin: 0 0 10px;
  padding: 0 4px 0 0;
  overflow-y: auto;
  scrollbar-width: thin;
  scrollbar-color: rgba(150, 140, 120, 0.45) transparent;
}
.reminder-list li {
  font-size: var(--fs-body);
  font-weight: 600;
  color: var(--ink);
  line-height: 1.6;
  padding: 4px 10px;
  word-break: break-word;
  background: #fffaf1;
  border-radius: 10px;
  margin-bottom: 6px;
}
.reminder-list li:last-child {
  margin-bottom: 0;
}
.reminder-ok {
  flex: none;
  align-self: center;
  background: var(--mint);
  color: var(--mint-ink);
  border: none;
  border-radius: 999px;
  padding: 7px 28px;
  font-family: inherit;
  font-size: var(--fs-small);
  font-weight: 600;
  cursor: pointer;
  transition: filter 0.15s;
}
.reminder-ok:hover {
  filter: brightness(0.97);
}
</style>
