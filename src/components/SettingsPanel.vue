<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { api } from '../api'
import { doneIcon, setDoneIcon, type DoneIcon } from '../lib/prefs'

const emit = defineEmits<{ (e: 'close'): void }>()

type FontSize = 'small' | 'medium' | 'large'
const FONT_OPTIONS: { value: FontSize; label: string }[] = [
  { value: 'small', label: '小' },
  { value: 'medium', label: '中' },
  { value: 'large', label: '大' },
]
const DONE_ICONS: { value: DoneIcon; label: string; preview: string }[] = [
  { value: 'crown', label: '王冠', preview: '👑' },
  { value: 'hundred', label: '100 分打勾', preview: '💯' },
  { value: 'sun', label: '小太阳', preview: '☀️' },
]
const fontSize = ref<FontSize>(
  document.body.dataset.font === 'medium' || document.body.dataset.font === 'large'
    ? document.body.dataset.font
    : 'small',
)

function setFontSize(size: FontSize) {
  fontSize.value = size
  document.body.dataset.font = size
  try {
    localStorage.setItem('tw-font-size', size)
  } catch {
    /* 忽略存储失败 */
  }
}

const autostart = ref(false)
const widgetVisible = ref(false)
const message = ref('')
const busy = ref(false)

onMounted(async () => {
  try {
    autostart.value = await api.autostart.get()
    widgetVisible.value = await api.settings.get<boolean>('widget_visible', false)
  } catch (e) {
    message.value = String(e)
  }
})

async function toggleAutostart() {
  const next = !autostart.value
  try {
    await api.autostart.set(next)
    autostart.value = next
  } catch (e) {
    message.value = String(e)
  }
}

async function toggleWidget() {
  const next = !widgetVisible.value
  try {
    await api.widget.setVisible(next)
    widgetVisible.value = next
  } catch (e) {
    message.value = String(e)
  }
}

async function exportBackup() {
  busy.value = true
  message.value = ''
  try {
    const res = await api.backup.export()
    if (res.canceled) return
    message.value = `已导出到 ${res.filePath ?? ''}`
  } catch (e) {
    message.value = String(e)
  } finally {
    busy.value = false
  }
}

async function importBackup() {
  if (!confirm('导入将覆盖同 id 且更新时间更新的条目，并恢复备份中的等级经验与称号，继续？')) return
  busy.value = true
  message.value = ''
  try {
    const res = await api.backup.import()
    if (res.canceled) return
    message.value = `导入完成：新增 ${res.created ?? 0}，更新 ${res.updated ?? 0}，跳过 ${res.skipped ?? 0}`
  } catch (e) {
    message.value = String(e)
  } finally {
    busy.value = false
  }
}
</script>

<template>
  <div class="modal-mask" @click.self="emit('close')">
    <div class="settings-card">
      <h3>设置</h3>
      <div class="srow">
        <span>字体大小</span>
        <div class="seg">
          <button
            v-for="opt in FONT_OPTIONS"
            :key="opt.value"
            type="button"
            class="seg-btn"
            :class="{ active: fontSize === opt.value }"
            @click="setFontSize(opt.value)"
          >
            {{ opt.label }}
          </button>
        </div>
      </div>
      <div class="srow">
        <span>完成图标</span>
        <div class="seg">
          <button
            v-for="opt in DONE_ICONS"
            :key="opt.value"
            type="button"
            class="seg-btn icon-btn"
            :class="{ active: doneIcon === opt.value }"
            :title="opt.label"
            @click="setDoneIcon(opt.value)"
          >
            <svg
              v-if="opt.value === 'crown'"
              viewBox="0 0 24 24"
              width="15"
              height="15"
              aria-hidden="true"
              style="vertical-align: -2px"
            >
              <path
                d="M5.5 16.5L3.8 8l4.7 3.2L12 5.7l3.5 5.5 4.7-3.2-1.7 8.5z"
                fill="#ffe7a8"
                stroke="#d9a23f"
                stroke-width="1.5"
                stroke-linejoin="round"
              />
              <path d="M5.5 19h13" stroke="#d9a23f" stroke-width="1.5" stroke-linecap="round" />
            </svg>
            <template v-else>{{ opt.preview }}</template>
          </button>
        </div>
      </div>
      <div class="srow">
        <span>开机自启</span>
        <button
          type="button"
          class="switch"
          :class="{ on: autostart }"
          role="switch"
          :aria-checked="autostart"
          @click="toggleAutostart"
        ></button>
      </div>
      <div class="srow">
        <span>桌面挂件</span>
        <button
          type="button"
          class="switch"
          :class="{ on: widgetVisible }"
          role="switch"
          :aria-checked="widgetVisible"
          @click="toggleWidget"
        ></button>
      </div>
      <div class="sbtns">
        <button type="button" class="pill mint" :disabled="busy" @click="exportBackup">导出备份</button>
        <button type="button" class="pill ghost" :disabled="busy" @click="importBackup">导入备份</button>
      </div>
      <p class="hint">备份包含条目、等级经验与当前称号；导入不会重复发放经验。</p>
      <p v-if="message" class="message">{{ message }}</p>
      <div class="btnrow">
        <button type="button" class="pill ghost" @click="emit('close')">关闭</button>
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
  z-index: 60;
  padding: 24px;
}
.settings-card {
  width: 360px;
  max-width: 100%;
  background: #fff;
  border: 1px solid var(--line);
  border-radius: 18px;
  padding: 18px 20px;
  box-shadow: var(--shadow);
}
h3 {
  font-size: 15px;
  margin: 0 0 12px;
}
.srow {
  display: flex;
  justify-content: space-between;
  align-items: center;
  padding: 10px 0;
  border-bottom: 1px dashed #f3eee4;
  font-size: 13px;
}
.srow:last-of-type {
  border-bottom: none;
}
.seg {
  display: flex;
  gap: 3px;
  background: #f5f0e4;
  border-radius: 99px;
  padding: 3px;
}
.seg-btn {
  border: none;
  background: transparent;
  border-radius: 99px;
  padding: 3px 12px;
  font-family: inherit;
  font-size: 12px;
  color: #8d8a80;
  cursor: pointer;
}
.seg-btn.active {
  background: #fff;
  color: var(--mint-ink);
  font-weight: 700;
  box-shadow: 0 1px 4px rgba(0, 0, 0, 0.06);
}
.icon-btn {
  padding: 3px 10px;
  font-size: 14px;
  line-height: 1.2;
}
.switch {
  width: 38px;
  height: 22px;
  border-radius: 99px;
  background: #e4ded2;
  border: none;
  position: relative;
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
.sbtns {
  display: flex;
  gap: 10px;
  margin-top: 14px;
}
.sbtns .pill {
  flex: 1;
  text-align: center;
  padding: 9px 0;
  font-size: 13px;
}
.hint {
  font-size: 11px;
  color: var(--muted);
  margin: 12px 0 0;
  line-height: 1.6;
}
.message {
  font-size: 12px;
  color: var(--mint-ink);
  margin: 8px 0 0;
  word-break: break-all;
}
.btnrow {
  display: flex;
  justify-content: flex-end;
  margin-top: 12px;
}
.btnrow .pill {
  padding: 6px 14px;
  font-size: 13px;
}
</style>
