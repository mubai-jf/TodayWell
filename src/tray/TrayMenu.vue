<script setup lang="ts">
import { onMounted, onUnmounted, ref } from 'vue'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { api } from '../api'
import type { TraySummary } from '../types'

const mod = navigator.userAgent.includes('Mac') ? '⌘' : 'Ctrl'
const summary = ref<TraySummary>({
  todo_done: 0,
  todo_total: 0,
  note_total: 0,
  widget_visible: false,
  autostart: false,
})
let unlisten: UnlistenFn | undefined

async function load() {
  try {
    summary.value = await api.tray.summary()
  } catch {
    /* 忽略刷新失败 */
  }
}

function act(action: string) {
  void api.tray.action(action).catch(() => {})
}

onMounted(async () => {
  await load()
  unlisten = await listen('tray-menu:refresh', () => {
    void load()
  })
})

onUnmounted(() => {
  unlisten?.()
})
</script>

<template>
  <div class="tm-wrap">
    <div class="tm-card">
      <button type="button" class="tm-item stat" @click="act('open_todo')">
        <span class="dot todo"></span>
        <span class="label">待办</span>
        <span class="num">{{ summary.todo_done }}/{{ summary.todo_total }}</span>
      </button>
      <button type="button" class="tm-item stat" @click="act('open_note')">
        <span class="dot note"></span>
        <span class="label">备注</span>
        <span class="num">{{ summary.note_total }}</span>
      </button>
      <div class="tm-sep"></div>
      <button type="button" class="tm-item" @click="act('new_todo')">
        <span class="label">新增待办</span>
        <span class="kbd">{{ mod }}+Alt+T</span>
      </button>
      <button type="button" class="tm-item" @click="act('new_note')">
        <span class="label">新增备注</span>
        <span class="kbd">{{ mod }}+Alt+N</span>
      </button>
      <button type="button" class="tm-item" @click="act('toggle_main')">
        <span class="label">显示/隐藏主窗口</span>
        <span class="kbd">{{ mod }}+Shift+Space</span>
      </button>
      <button type="button" class="tm-item" @click="act('toggle_widget')">
        <span class="label">显示桌面挂件</span>
        <span class="check" :class="{ on: summary.widget_visible }">{{ summary.widget_visible ? '✓' : '' }}</span>
      </button>
      <button type="button" class="tm-item" @click="act('toggle_autostart')">
        <span class="label">开机自启</span>
        <span class="check" :class="{ on: summary.autostart }">{{ summary.autostart ? '✓' : '' }}</span>
      </button>
      <div class="tm-sep"></div>
      <button type="button" class="tm-item danger" @click="act('quit')">退出</button>
    </div>
  </div>
</template>

<style scoped>
.tm-wrap {
  height: 100%;
  padding: 8px;
}
.tm-card {
  height: 100%;
  background: #fffdf9;
  border: 1px solid var(--line);
  border-radius: 14px;
  box-shadow: var(--shadow);
  padding: 6px;
  display: flex;
  flex-direction: column;
  gap: 1px;
  overflow: hidden;
}
.tm-item {
  display: flex;
  align-items: center;
  gap: 8px;
  border: none;
  background: transparent;
  border-radius: 8px;
  padding: 7px 10px;
  font-family: inherit;
  font-size: 13px;
  color: var(--ink);
  cursor: pointer;
  text-align: left;
  width: 100%;
}
.tm-item:hover {
  background: #f4faf6;
}
.tm-item.stat {
  font-weight: 600;
}
.tm-item .label {
  flex: 1;
}
.tm-item .num {
  color: var(--muted);
  font-weight: 600;
  font-size: 12px;
}
.tm-item .kbd {
  color: #b3ac9d;
  font-size: 11px;
  white-space: nowrap;
}
.dot {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  flex: none;
}
.dot.todo {
  background: #7fa650;
}
.dot.note {
  background: #f29b4b;
}
.tm-sep {
  height: 1px;
  background: #f0eadf;
  margin: 4px 8px;
}
.check {
  width: 16px;
  height: 16px;
  border-radius: 50%;
  border: 1px solid #dcd6c8;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: 10px;
  color: transparent;
  flex: none;
}
.check.on {
  background: var(--mint-deep);
  border-color: var(--mint-deep);
  color: #fff;
}
.danger {
  color: #c46a6a;
}
</style>
