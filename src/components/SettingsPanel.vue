<script setup lang="ts">
import { onMounted, ref } from 'vue'
import { getVersion } from '@tauri-apps/api/app'
import { api } from '../api'
import { doneIcon, setDoneIcon, type DoneIcon } from '../lib/prefs'
import { accountState, setAccountState } from '../lib/account'
import ConfirmDialog from './ConfirmDialog.vue'

const emit = defineEmits<{ (e: 'close'): void }>()

const isWindows =
  typeof document !== 'undefined' && document.body.classList.contains('is-windows')

const account = accountState
const authOpen = ref(false)
const shortcutsOpen = ref(false)
const authMode = ref<'login' | 'register'>('login')
const authPhone = ref('')
const authPassword = ref('')
const authError = ref('')
const authBusy = ref(false)
const appVersion = ref('0.1.0')

function maskPhone(phone: string | null): string {
  if (!phone) return ''
  return `${phone.slice(0, 3)}****${phone.slice(7)}`
}

function translateAuthError(err: unknown): string {
  const text = String(err)
  if (text.includes('PHONE_EXISTS')) return '该手机号已注册，请直接登录'
  if (text.includes('INVALID_CREDENTIALS')) return '手机号或密码不正确'
  if (text.includes('INVALID_PHONE')) return '手机号格式不正确'
  if (text.includes('INVALID_PASSWORD')) return '密码需为 6 位'
  if (text.includes('NOT_LOGGED_IN')) return '请先登录'
  return text
}

async function toggleSync() {
  message.value = ''
  if (account.value.sync_enabled) {
    try {
      setAccountState(await api.account.setSyncEnabled(false))
    } catch (e) {
      message.value = translateAuthError(e)
    }
    return
  }
  if (account.value.logged_in) {
    try {
      setAccountState(await api.account.setSyncEnabled(true))
    } catch (e) {
      message.value = translateAuthError(e)
    }
    return
  }
  switchAuth('login')
  authOpen.value = true
}

function switchAuth(mode: 'login' | 'register') {
  authMode.value = mode
  authError.value = ''
}

async function submitAuth() {
  const phone = authPhone.value.trim()
  const password = authPassword.value
  if (!/^1\d{10}$/.test(phone)) {
    authError.value = '请输入 11 位手机号'
    return
  }
  if (password.length !== 6) {
    authError.value = '密码需为 6 位'
    return
  }
  authBusy.value = true
  authError.value = ''
  try {
    if (authMode.value === 'register') {
      await api.account.register(phone, password)
    } else {
      await api.account.login(phone, password)
    }
    setAccountState(await api.account.setSyncEnabled(true))
    authOpen.value = false
    message.value =
      authMode.value === 'register'
        ? '注册成功，已自动登录并开启数据同步'
        : '登录成功，已开启数据同步'
  } catch (e) {
    authError.value = translateAuthError(e)
  } finally {
    authBusy.value = false
  }
}

async function logout() {
  try {
    setAccountState(await api.account.logout())
    message.value = '已退出登录'
  } catch (e) {
    message.value = translateAuthError(e)
  }
}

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
  try {
    appVersion.value = await getVersion()
  } catch {
    /* 获取失败时保留默认版本号 */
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

const showImportConfirm = ref(false)

function importBackup() {
  showImportConfirm.value = true
}

async function confirmImportBackup() {
  showImportConfirm.value = false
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
      <div class="head-row">
        <h3>设置</h3>
        <button type="button" class="pill ghost close-btn" @click="emit('close')">关闭</button>
      </div>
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
            <template v-else-if="!isWindows">{{ opt.preview }}</template>
            <svg
              v-else-if="opt.value === 'hundred'"
              viewBox="0 0 24 24"
              width="15"
              height="15"
              aria-hidden="true"
              style="vertical-align: -2px"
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
            <svg
              v-else
              viewBox="0 0 24 24"
              width="15"
              height="15"
              aria-hidden="true"
              style="vertical-align: -2px"
            >
              <circle cx="12" cy="12" r="4.2" fill="#ffd761" stroke="#e0a323" stroke-width="1.4" />
              <path
                d="M12 3.2v2.4M12 18.4v2.4M3.2 12h2.4M18.4 12h2.4M5.8 5.8l1.7 1.7M16.5 16.5l1.7 1.7M18.2 5.8l-1.7 1.7M7.5 16.5l-1.7 1.7"
                stroke="#e0a323"
                stroke-width="1.7"
                stroke-linecap="round"
              />
            </svg>
          </button>
        </div>
      </div>
      <div class="srow sync-row">
        <div class="sync-label">
          <span>数据同步</span>
          <span class="account-hint">
            <template v-if="account.logged_in">已登录：{{ maskPhone(account.phone) }}</template>
            <template v-else>未登录</template>
          </span>
        </div>
        <div class="sync-right">
          <button
            v-if="account.logged_in"
            type="button"
            class="link-btn"
            @click="logout"
          >
            退出
          </button>
          <button
            type="button"
            class="switch"
            :class="{ on: account.sync_enabled }"
            role="switch"
            :aria-checked="account.sync_enabled"
            @click="toggleSync"
          ></button>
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
      <div class="srow">
        <span>快捷键</span>
        <button type="button" class="pill ghost shortcuts-btn" @click="shortcutsOpen = true">
          查看
        </button>
      </div>
      <div class="sbtns">
        <button type="button" class="pill mint" :disabled="busy" @click="exportBackup">导出备份</button>
        <button type="button" class="pill ghost" :disabled="busy" @click="importBackup">导入备份</button>
      </div>
      <p class="hint">备份包含条目、等级经验与当前称号；导入不会重复发放经验。</p>
      <p v-if="message" class="message">{{ message }}</p>
      <p class="footer-line">今日事 TodayWell v{{ appVersion }} · 作者：mubai-jf</p>
    </div>

    <div v-if="shortcutsOpen" class="auth-mask" @click.self="shortcutsOpen = false">
      <div class="auth-card shortcuts-card">
        <div class="head-row">
          <h3>快捷键</h3>
          <button type="button" class="pill ghost close-btn" @click="shortcutsOpen = false">
            关闭
          </button>
        </div>
        <p class="sc-group">全局</p>
        <ul class="sc-list">
          <li>
            <span>显示/隐藏主界面</span>
            <span class="sc-keys">⌘/Ctrl+Shift+Space</span>
          </li>
          <li>
            <span>快速新建待办</span>
            <span class="sc-keys">⌘/Ctrl+Alt+T</span>
          </li>
          <li>
            <span>快速新建备注</span>
            <span class="sc-keys">⌘/Ctrl+Alt+N</span>
          </li>
        </ul>
        <p class="sc-group">编辑待办 / 备注时</p>
        <ul class="sc-list">
          <li>
            <span>换行</span>
            <span class="sc-keys">Enter</span>
          </li>
          <li>
            <span>保存</span>
            <span class="sc-keys">Shift+Enter / ⌘/Ctrl+Enter</span>
          </li>
          <li>
            <span>取消</span>
            <span class="sc-keys">Esc</span>
          </li>
        </ul>
        <p class="sc-group">桌面挂件快捷新增</p>
        <ul class="sc-list">
          <li>
            <span>保存新增</span>
            <span class="sc-keys">Enter</span>
          </li>
          <li>
            <span>取消</span>
            <span class="sc-keys">Esc</span>
          </li>
        </ul>
      </div>
    </div>

    <div v-if="authOpen" class="auth-mask" @click.self="authOpen = false">
      <div class="auth-card">
        <h3>{{ authMode === 'register' ? '注册账号' : '登录账号' }}</h3>
        <label class="afield">
          <span>手机号</span>
          <input
            v-model="authPhone"
            class="ainput"
            type="tel"
            maxlength="11"
            placeholder="请输入 11 位手机号"
            @keyup.enter="submitAuth"
          />
        </label>
        <label class="afield">
          <span>密码</span>
          <input
            v-model="authPassword"
            class="ainput"
            type="password"
            maxlength="6"
            placeholder="6 位密码"
            @keyup.enter="submitAuth"
          />
        </label>
        <p v-if="authError" class="auth-error">{{ authError }}</p>
        <button
          type="button"
          class="pill mint auth-submit"
          :disabled="authBusy"
          @click="submitAuth"
        >
          {{ authMode === 'register' ? '注册并登录' : '登录并开启同步' }}
        </button>
        <div class="auth-switch">
          <template v-if="authMode === 'register'">
            已有账号？
            <button type="button" class="link-btn" @click="switchAuth('login')">去登录</button>
          </template>
          <template v-else>
            还没有账号？
            <button type="button" class="link-btn" @click="switchAuth('register')">立即注册</button>
          </template>
        </div>
        <p class="hint">
          云端同步还在打磨中，暂时开不了哦～账号密码仅保存在本机。
        </p>
      </div>
    </div>

    <ConfirmDialog
      v-if="showImportConfirm"
      message="导入将覆盖同 id 且更新时间更新的条目，并恢复备份中的等级经验与称号，继续？"
      confirm-text="导入"
      @confirm="confirmImportBackup"
      @cancel="showImportConfirm = false"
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
.sync-label {
  display: flex;
  flex-direction: column;
  gap: 3px;
}
.account-hint {
  font-size: 11px;
  color: var(--muted);
}
.sync-right {
  display: flex;
  align-items: center;
  gap: 8px;
}
.link-btn {
  border: none;
  background: transparent;
  color: var(--mint-ink);
  font-family: inherit;
  font-size: 12px;
  cursor: pointer;
  padding: 0;
}
.auth-mask {
  position: fixed;
  inset: 0;
  background: rgba(74, 74, 66, 0.25);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 70;
  padding: 24px;
}
.auth-card {
  width: 320px;
  max-width: 100%;
  background: #fff;
  border: 1px solid var(--line);
  border-radius: 16px;
  box-shadow: var(--shadow);
  padding: 18px 20px;
}
.auth-card h3 {
  margin: 0 0 14px;
  font-size: 15px;
}
.afield {
  display: block;
  margin-bottom: 12px;
  font-size: 12px;
  color: var(--muted);
}
.afield > span {
  display: block;
  margin-bottom: 4px;
}
.ainput {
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
.ainput:focus {
  border-color: var(--mint-deep);
}
.auth-error {
  color: #c46a6a;
  font-size: 12px;
  margin: 0 0 8px;
}
.auth-submit {
  width: 100%;
  padding: 9px 0;
  font-size: 13px;
}
.auth-switch {
  margin-top: 12px;
  font-size: 12px;
  color: var(--muted);
  text-align: center;
}
.auth-card .hint {
  margin-top: 10px;
}
.head-row {
  display: flex;
  align-items: center;
  justify-content: space-between;
  margin-bottom: 6px;
}
.head-row h3 {
  margin: 0;
}
.close-btn {
  padding: 4px 12px;
  font-size: 12px;
}
.shortcuts-btn {
  padding: 4px 12px;
  font-size: 12px;
}
.shortcuts-card {
  width: 340px;
}
.shortcuts-card .head-row {
  margin-bottom: 10px;
}
.sc-group {
  margin: 10px 0 4px;
  font-size: 11px;
  color: var(--muted);
}
.sc-group:first-of-type {
  margin-top: 0;
}
.sc-list {
  list-style: none;
  margin: 0;
  padding: 0;
}
.sc-list li {
  display: flex;
  justify-content: space-between;
  align-items: center;
  gap: 12px;
  padding: 7px 0;
  border-bottom: 1px dashed #f3eee4;
  font-size: 12px;
  color: var(--ink);
}
.sc-list li:last-child {
  border-bottom: none;
}
.sc-keys {
  font-size: 11px;
  color: #8d8a80;
  background: #fffaf1;
  border: 1px solid #f2ece0;
  border-radius: 6px;
  padding: 2px 6px;
  white-space: nowrap;
}
.footer-line {
  margin: 8px 0 0;
  font-size: 11px;
  color: #c0baad;
  text-align: center;
  letter-spacing: 0.5px;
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
