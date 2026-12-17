<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref } from 'vue'
import type { UnlistenFn } from '@tauri-apps/api/event'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { LogicalSize } from '@tauri-apps/api/dpi'
import { api } from '../api'
import type { Entry } from '../types'
import { nowTimeStr, todayStr } from '../lib/date'
import { overdueSourceLabel, reminderLabel } from '../lib/todos'
import EntryContextMenu from '../components/EntryContextMenu.vue'

const isMac = navigator.userAgent.includes('Mac')

const today = ref(todayStr())
const dayEntries = ref<Entry[]>([])
const overdue = ref<Entry[]>([])
let unlisten: UnlistenFn | undefined
let timer: number | undefined
const listEl = ref<HTMLElement | null>(null)
const scrollingList = ref(false)
let scrollHideTimer: number | undefined

function markScrolling() {
  scrollingList.value = true
  if (scrollHideTimer !== undefined) window.clearTimeout(scrollHideTimer)
  scrollHideTimer = window.setTimeout(() => {
    scrollingList.value = false
  }, 700)
}

function onListScroll() {
  markScrolling()
}

function onWheel(e: WheelEvent) {
  const el = listEl.value
  if (!el) return
  if (Math.abs(e.deltaY) <= Math.abs(e.deltaX)) return
  e.preventDefault()
  el.scrollTop += e.deltaY
  markScrolling()
}

async function load() {
  today.value = todayStr()
  const day = await api.entries.listByDate(today.value)
  const overdueList = await api.entries.listOverdue(today.value, nowTimeStr())
  dayEntries.value = day
  overdue.value = overdueList
}

type GroupKey = 'overdue' | 'todo' | 'done' | 'note'
const GROUP_COLLAPSED_KEY = 'tw-day-groups-collapsed'

function loadGroupCollapsed(): Record<GroupKey, boolean> {
  const fallback: Record<GroupKey, boolean> = {
    overdue: false,
    todo: false,
    done: false,
    note: false,
  }
  try {
    if (typeof localStorage === 'undefined') return fallback
    const raw = localStorage.getItem(GROUP_COLLAPSED_KEY)
    if (!raw) return fallback
    const parsed = JSON.parse(raw) as Partial<Record<GroupKey, unknown>>
    return {
      overdue: parsed.overdue === true,
      todo: parsed.todo === true,
      done: parsed.done === true,
      note: parsed.note === true,
    }
  } catch {
    return fallback
  }
}

const collapsed = ref<Record<GroupKey, boolean>>(loadGroupCollapsed())

function toggleGroup(key: GroupKey) {
  collapsed.value[key] = !collapsed.value[key]
  try {
    if (typeof localStorage !== 'undefined') {
      localStorage.setItem(GROUP_COLLAPSED_KEY, JSON.stringify(collapsed.value))
    }
  } catch {
    /* 忽略存储失败 */
  }
}

const overdueIds = computed(() => new Set(overdue.value.map((e) => e.id)))
const pendingTodos = computed(() =>
  dayEntries.value.filter(
    (e) => e.kind === 'todo' && e.done_at === null && !overdueIds.value.has(e.id),
  ),
)
const doneTodos = computed(() =>
  dayEntries.value.filter((e) => e.kind === 'todo' && e.done_at !== null),
)
const notes = computed(() => dayEntries.value.filter((e) => e.kind === 'note'))
const isEmpty = computed(
  () =>
    overdue.value.length === 0 &&
    pendingTodos.value.length === 0 &&
    doneTodos.value.length === 0 &&
    notes.value.length === 0,
)

const WIDGET_MIN_W = 220
const WIDGET_MIN_H = 200
const WIDGET_MAX_H = 640
const WIDGET_COLLAPSED_H = 48
const COLLAPSED_KEY = 'tw-widget-collapsed'
const EXPANDED_H_KEY = 'tw-widget-expanded-h'

const widgetCollapsed = ref(false)
const hoverExpanded = ref(false)
const isCompact = computed(() => widgetCollapsed.value && !hoverExpanded.value)
try {
  widgetCollapsed.value =
    typeof localStorage !== 'undefined' && localStorage.getItem(COLLAPSED_KEY) === '1'
} catch {
  widgetCollapsed.value = false
}

function savedExpandedHeight(): number {
  try {
    const raw = Number(localStorage.getItem(EXPANDED_H_KEY))
    if (Number.isFinite(raw) && raw >= WIDGET_MIN_H) return Math.min(raw, WIDGET_MAX_H)
  } catch {
    /* 忽略读取失败 */
  }
  return 380
}

function rememberExpandedHeight() {
  try {
    localStorage.setItem(EXPANDED_H_KEY, String(Math.max(window.innerHeight, WIDGET_MIN_H)))
  } catch {
    /* 忽略存储失败 */
  }
}

async function applyWidgetLayout(compact: boolean, heightOverride?: number) {
  const win = getCurrentWindow()
  const width = Math.max(window.innerWidth, WIDGET_MIN_W)
  const height = compact
    ? WIDGET_COLLAPSED_H
    : (heightOverride ?? savedExpandedHeight())
  try {
    await win.setMinSize(
      new LogicalSize(WIDGET_MIN_W, compact ? WIDGET_COLLAPSED_H : WIDGET_MIN_H),
    )
    await win.setSize(new LogicalSize(width, height))
  } catch {
    /* 忽略尺寸调整失败 */
  }
}

function persistCollapsed(collapsed: boolean) {
  try {
    localStorage.setItem(COLLAPSED_KEY, collapsed ? '1' : '0')
  } catch {
    /* 忽略存储失败 */
  }
}

function toggleWidgetCollapsed() {
  hoverArmed = false
  if (widgetCollapsed.value) {
    widgetCollapsed.value = false
    hoverExpanded.value = false
    persistCollapsed(false)
    void applyWidgetLayout(false)
  } else {
    rememberExpandedHeight()
    widgetCollapsed.value = true
    hoverExpanded.value = false
    persistCollapsed(true)
    void applyWidgetLayout(true)
  }
  syncHoverPoll()
}

function onWidgetHoverEnter() {
  if (isMac) return
  if (!widgetCollapsed.value || hoverExpanded.value) return
  hoverExpanded.value = true
  void applyWidgetLayout(false)
}

function onWidgetHoverLeave() {
  if (isMac) return
  if (!hoverExpanded.value) return
  if (ctxMenu.value || addingKind.value || editingId.value) return
  hoverExpanded.value = false
  void applyWidgetLayout(true)
}

let hoverPoll: number | undefined
let hoverArmed = false

async function pollHover() {
  if (document.hidden) return
  let inside = false
  try {
    inside = await api.widget.pointerInside()
  } catch {
    return
  }
  if (!inside) {
    hoverArmed = true
    if (!hoverExpanded.value) return
    if (ctxMenu.value || addingKind.value || editingId.value) return
    hoverExpanded.value = false
    void applyWidgetLayout(true)
    return
  }
  if (!hoverArmed || hoverExpanded.value || !widgetCollapsed.value) return
  hoverExpanded.value = true
  void applyWidgetLayout(false)
}

function syncHoverPoll() {
  if (!isMac) return
  const need = widgetCollapsed.value && !document.hidden
  if (need && hoverPoll === undefined) {
    hoverPoll = window.setInterval(() => {
      void pollHover()
    }, 120)
  } else if (!need && hoverPoll !== undefined) {
    window.clearInterval(hoverPoll)
    hoverPoll = undefined
  }
}

function onVisibilityChange() {
  syncHoverPoll()
}

function onDocMouseLeave() {
  if (isMac) return
  if (!ctxMenu.value) return
  ctxMenu.value = null
  if (hoverExpanded.value) {
    hoverExpanded.value = false
    void applyWidgetLayout(true)
  }
}

function onDocMouseOut(e: MouseEvent) {
  if (!e.relatedTarget) onDocMouseLeave()
}

onMounted(async () => {
  document.addEventListener('contextmenu', onDocContextMenu)
  document.documentElement.addEventListener('mouseleave', onDocMouseLeave)
  document.addEventListener('mouseout', onDocMouseOut)
  document.addEventListener('visibilitychange', onVisibilityChange)
  if (widgetCollapsed.value) void applyWidgetLayout(true)
  syncHoverPoll()
  await load()
  unlisten = await api.entries.onChanged(() => {
    void load()
  })
  timer = window.setInterval(() => {
    void load()
  }, 30_000)
})

onUnmounted(() => {
  document.removeEventListener('contextmenu', onDocContextMenu)
  document.documentElement.removeEventListener('mouseleave', onDocMouseLeave)
  document.removeEventListener('mouseout', onDocMouseOut)
  document.removeEventListener('visibilitychange', onVisibilityChange)
  if (hoverPoll !== undefined) window.clearInterval(hoverPoll)
  unlisten?.()
  if (timer !== undefined) window.clearInterval(timer)
  if (scrollHideTimer !== undefined) window.clearTimeout(scrollHideTimer)
})

const dateLabel = computed(() => {
  const [y, m, d] = today.value.split('-').map(Number)
  const names = ['日', '一', '二', '三', '四', '五', '六']
  return `${m}月${d}日 周${names[new Date(y, m - 1, d).getDay()]}`
})

async function toggleDone(e: Entry) {
  await api.entries.setDone(e.id, e.done_at === null)
}
function open(id?: string) {
  void api.widget.openMain(id)
}

let headerStart: { x: number; y: number; moved: boolean } | null = null

function onHeaderMove(e: PointerEvent) {
  if (!headerStart || headerStart.moved) return
  if (Math.hypot(e.clientX - headerStart.x, e.clientY - headerStart.y) > 4) {
    headerStart.moved = true
    window.removeEventListener('pointermove', onHeaderMove)
    void getCurrentWindow()
      .startDragging()
      .catch(() => {})
  }
}

function onHeaderUp() {
  window.removeEventListener('pointermove', onHeaderMove)
  if (headerStart && !headerStart.moved) open()
  headerStart = null
}

function onHeaderDown(e: PointerEvent) {
  if (e.button !== 0) return
  headerStart = { x: e.clientX, y: e.clientY, moved: false }
  window.addEventListener('pointermove', onHeaderMove)
  window.addEventListener('pointerup', onHeaderUp, { once: true })
}

const ctxMenu = ref<{ x: number; y: number } | null>(null)
const addingKind = ref<'todo' | 'note' | null>(null)
const quickText = ref('')
const quickInput = ref<HTMLInputElement | null>(null)

function onDocContextMenu(e: MouseEvent) {
  e.preventDefault()
  const target = e.target as Element | null
  if (ctxMenu.value && target && target.closest && target.closest('.ctx-menu')) return
  const x = Math.max(8, Math.min(e.clientX, window.innerWidth - 158))
  const y = Math.max(8, Math.min(e.clientY, window.innerHeight - 96))
  ctxMenu.value = { x, y }
}

function closeCtxMenu() {
  ctxMenu.value = null
}

async function startAdd(kind: 'todo' | 'note') {
  ctxMenu.value = null
  addingKind.value = kind
  quickText.value = ''
  await nextTick()
  quickInput.value?.focus()
}

function cancelAdd() {
  addingKind.value = null
  quickText.value = ''
}

async function submitAdd() {
  const kind = addingKind.value
  if (!kind) return
  const text = quickText.value.trim()
  if (!text) {
    cancelAdd()
    return
  }
  addingKind.value = null
  quickText.value = ''
  try {
    if (kind === 'todo') {
      await api.entries.create({ kind: 'todo', date: todayStr(), title: text })
    } else {
      await api.entries.create({ kind: 'note', date: todayStr(), content: text })
    }
  } catch {
    /* 忽略失败，下次可重新新增 */
  }
}

function onQuickBlur() {
  if (addingKind.value) void submitAdd()
}

const editingId = ref<string | null>(null)
const editingKind = ref<'todo' | 'note' | null>(null)
const editingText = ref('')
const editInput = ref<HTMLTextAreaElement | null>(null)

function setEditRef(el: unknown) {
  editInput.value = (el as HTMLTextAreaElement | null) ?? null
}

async function startEdit(e: Entry) {
  if (addingKind.value) void submitAdd()
  editingId.value = e.id
  editingKind.value = e.kind
  editingText.value = e.kind === 'todo' ? e.title : e.content
  await nextTick()
  const el = editInput.value
  if (el) {
    el.focus()
    const len = el.value.length
    el.setSelectionRange(len, len)
  }
}

function cancelEdit() {
  editingId.value = null
  editingKind.value = null
  editingText.value = ''
}

async function saveEdit() {
  const id = editingId.value
  const kind = editingKind.value
  if (!id || !kind) return
  const text = editingText.value
  cancelEdit()
  if (!text.trim()) return
  try {
    if (kind === 'todo') {
      await api.entries.update(id, { title: text })
    } else {
      await api.entries.update(id, { content: text })
    }
  } catch {
    /* 忽略保存失败，条目保留原内容 */
  }
}

function onEditKeydown(e: KeyboardEvent, kind: 'todo' | 'note') {
  if (e.key === 'Escape') {
    e.preventDefault()
    cancelEdit()
    return
  }
  const confirmEnter =
    e.key === 'Enter' && (kind === 'todo' || e.metaKey || e.ctrlKey) && !e.shiftKey
  if (confirmEnter) {
    e.preventDefault()
    void saveEdit()
  }
}

function startResize(e: PointerEvent) {
  e.preventDefault()
  e.stopPropagation()
  void getCurrentWindow()
    .startResizeDragging('SouthEast')
    .catch(() => {})
}
</script>

<template>
  <div
    class="widget"
    :class="{ collapsed: isCompact }"
    data-tauri-drag-region
    @wheel="onWheel"
    @mouseenter="onWidgetHoverEnter"
    @mouseleave="onWidgetHoverLeave"
  >
    <div class="wh" title="点击打开今日事，按住可拖动" @pointerdown="onHeaderDown">
      <div class="wh-left">
        <button
          type="button"
          class="fold-btn"
          :title="widgetCollapsed ? '展开' : '折叠'"
          @pointerdown.stop
          @click.stop="toggleWidgetCollapsed"
        >
          <span class="fold-arrow" :class="{ c: widgetCollapsed }">▾</span>
        </button>
        <b>今日事</b>
      </div>
      <span>{{ dateLabel }}</span>
    </div>
    <div
      v-show="!isCompact"
      ref="listEl"
      class="list"
      :class="{ scrolling: scrollingList }"
      @scroll.passive="onListScroll"
    >
      <div v-if="addingKind" class="quick-add" :class="addingKind">
        <span class="qd"></span>
        <input
          ref="quickInput"
          v-model="quickText"
          class="quick-input"
          :maxlength="addingKind === 'note' ? 2000 : 200"
          :placeholder="addingKind === 'note' ? '记一条备注，回车保存' : '要做什么？回车保存'"
          @keydown.enter.prevent="submitAdd"
          @keydown.esc.prevent="cancelAdd"
          @blur="onQuickBlur"
        />
      </div>
      <section v-if="overdue.length > 0" class="group">
        <button type="button" class="ghead" @click="toggleGroup('overdue')">
          <span class="arr" :class="{ c: collapsed.overdue }">▾</span>
          逾期待办<span class="gc">{{ overdue.length }}</span>
        </button>
        <div v-show="!collapsed.overdue">
          <div v-for="e in overdue" :key="e.id" class="item">
            <button type="button" class="chk" aria-label="完成" @click.stop="toggleDone(e)"></button>
            <div v-if="editingId === e.id" class="body editing">
              <textarea
                :ref="setEditRef"
                v-model="editingText"
                class="quick-input edit-input"
                maxlength="200"
                @keydown="onEditKeydown($event, 'todo')"
                @blur="saveEdit"
              ></textarea>
            </div>
            <div v-else class="body" @dblclick.stop="startEdit(e)">
              <span class="t">{{ e.title }}</span>
              <span class="tag over">{{ overdueSourceLabel(e.date, today, e.time) }}</span>
              <span v-if="e.reminder_at !== null" class="rtag">
                🔔 {{ reminderLabel(e.reminder_at, e.date) }}
              </span>
            </div>
          </div>
        </div>
      </section>

      <section v-if="pendingTodos.length > 0" class="group">
        <button type="button" class="ghead" @click="toggleGroup('todo')">
          <span class="arr" :class="{ c: collapsed.todo }">▾</span>
          待办<span class="gc">{{ pendingTodos.length }}</span>
        </button>
        <div v-show="!collapsed.todo">
          <div v-for="e in pendingTodos" :key="e.id" class="item">
            <button type="button" class="chk" aria-label="完成" @click.stop="toggleDone(e)"></button>
            <div v-if="editingId === e.id" class="body editing">
              <textarea
                :ref="setEditRef"
                v-model="editingText"
                class="quick-input edit-input"
                maxlength="200"
                @keydown="onEditKeydown($event, 'todo')"
                @blur="saveEdit"
              ></textarea>
            </div>
            <div v-else class="body" @dblclick.stop="startEdit(e)">
              <span class="t">{{ e.title }}</span>
              <span v-if="e.time" class="tag">{{ e.time }}</span>
              <span v-if="e.reminder_at !== null" class="rtag">
                🔔 {{ reminderLabel(e.reminder_at, e.date) }}
              </span>
            </div>
          </div>
        </div>
      </section>

      <section v-if="doneTodos.length > 0" class="group">
        <button type="button" class="ghead" @click="toggleGroup('done')">
          <span class="arr" :class="{ c: collapsed.done }">▾</span>
          已完成<span class="gc">{{ doneTodos.length }}</span>
        </button>
        <div v-show="!collapsed.done">
          <div v-for="e in doneTodos" :key="e.id" class="item done">
            <button
              type="button"
              class="chk on"
              aria-label="取消完成"
              @click.stop="toggleDone(e)"
            >
              ✓
            </button>
            <div v-if="editingId === e.id" class="body editing">
              <textarea
                :ref="setEditRef"
                v-model="editingText"
                class="quick-input edit-input"
                maxlength="200"
                @keydown="onEditKeydown($event, 'todo')"
                @blur="saveEdit"
              ></textarea>
            </div>
            <div v-else class="body" @dblclick.stop="startEdit(e)">
              <span class="t">{{ e.title }}</span>
              <span v-if="e.reminder_at !== null" class="rtag">
                🔔 {{ reminderLabel(e.reminder_at, e.date) }}
              </span>
            </div>
          </div>
        </div>
      </section>

      <section v-if="notes.length > 0" class="group">
        <button type="button" class="ghead" @click="toggleGroup('note')">
          <span class="arr" :class="{ c: collapsed.note }">▾</span>
          备注<span class="gc">{{ notes.length }}</span>
        </button>
        <div v-show="!collapsed.note">
          <template v-for="e in notes" :key="e.id">
            <div v-if="editingId === e.id" class="wnote editing">
              <textarea
                :ref="setEditRef"
                v-model="editingText"
                class="quick-input edit-input note-edit"
                maxlength="2000"
                @keydown="onEditKeydown($event, 'note')"
                @blur="saveEdit"
              ></textarea>
            </div>
            <div v-else class="wnote" @dblclick.stop="startEdit(e)">
              {{ e.content }}
            </div>
          </template>
        </div>
      </section>

      <p v-if="isEmpty" class="empty">今天还没有记录，轻松一下吧～</p>
    </div>
    <div v-show="!isCompact" class="wfoot">今天也要好好爱自己</div>
    <div
      v-if="!isCompact"
      class="resize-handle"
      title="拖动调整大小"
      @pointerdown="startResize"
    ></div>
    <Teleport to="body">
      <EntryContextMenu
        v-if="ctxMenu"
        :x="ctxMenu.x"
        :y="ctxMenu.y"
        @close="closeCtxMenu"
        @select="startAdd"
      />
    </Teleport>
  </div>
</template>

<style scoped>
.widget {
  position: relative;
  height: 100%;
  background: var(--bg);
  border: 1px solid var(--line);
  border-radius: 18px;
  padding: 14px 14px 10px;
  box-shadow: var(--shadow);
  display: flex;
  flex-direction: column;
  overflow: hidden;
  user-select: none;
}
.resize-handle {
  position: absolute;
  right: 3px;
  bottom: 3px;
  width: 18px;
  height: 18px;
  cursor: nwse-resize;
  z-index: 5;
  touch-action: none;
  border-radius: 0 0 14px 0;
  background: linear-gradient(
    135deg,
    transparent 0,
    transparent 52%,
    rgba(160, 150, 130, 0.45) 52%,
    rgba(160, 150, 130, 0.45) 56%,
    transparent 56%,
    transparent 68%,
    rgba(160, 150, 130, 0.45) 68%,
    rgba(160, 150, 130, 0.45) 72%,
    transparent 72%
  );
}
.widget.collapsed {
  padding-bottom: 12px;
}
.widget.collapsed .wh {
  margin-bottom: 0;
}
.wh {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 4px;
  flex: none;
  cursor: pointer;
  user-select: none;
}
.wh-left {
  display: flex;
  align-items: center;
  gap: 2px;
}
.fold-btn {
  width: 20px;
  height: 20px;
  padding: 0;
  border: none;
  background: transparent;
  color: var(--muted);
  display: inline-flex;
  align-items: center;
  justify-content: center;
  cursor: pointer;
}
.fold-btn:hover {
  color: var(--ink);
}
.wh .fold-arrow {
  display: inline-block;
  font-size: 15px;
  line-height: 1;
  color: inherit;
  transition: transform 0.15s;
}
.wh .fold-arrow.c {
  transform: rotate(-90deg);
}
.wh b {
  font-size: 14px;
}
.wh span {
  font-size: 11px;
  color: var(--muted);
}
.list {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  overscroll-behavior: contain;
  padding-right: 4px;
  scrollbar-width: thin;
  scrollbar-color: transparent transparent;
}
.list.scrolling {
  scrollbar-color: rgba(150, 140, 120, 0.45) transparent;
}
.list::-webkit-scrollbar {
  width: 6px;
}
.list::-webkit-scrollbar-track {
  background: transparent;
}
.list::-webkit-scrollbar-thumb {
  background: transparent;
  border-radius: 99px;
}
.list.scrolling::-webkit-scrollbar-thumb {
  background: rgba(150, 140, 120, 0.45);
}
.group {
  margin-top: 4px;
}
.ghead {
  display: flex;
  align-items: center;
  gap: 4px;
  border: none;
  background: transparent;
  padding: 2px 0;
  font-family: inherit;
  font-size: 11px;
  color: var(--muted);
  cursor: pointer;
}
.ghead:hover {
  color: var(--ink);
}
.arr {
  display: inline-block;
  font-size: 9px;
  transition: transform 0.15s;
}
.arr.c {
  transform: rotate(-90deg);
}
.gc {
  color: #b8b2a5;
}
.item {
  display: flex;
  align-items: flex-start;
  gap: 7px;
  padding: 7px 0;
  border-bottom: 1px dashed #f3eee4;
}
.item:last-child {
  border-bottom: none;
}
.chk {
  width: 16px;
  height: 16px;
  border-radius: 6px;
  border: 1.5px solid #d9d3c5;
  background: #fff;
  flex: none;
  margin-top: 1px;
  padding: 0;
  font-size: 10px;
  color: #fff;
  display: inline-flex;
  align-items: center;
  justify-content: center;
}
.chk.on {
  background: var(--mint-deep);
  border-color: var(--mint-deep);
}
.body {
  flex: 1;
  border: none;
  background: transparent;
  text-align: left;
  padding: 0;
  font-family: inherit;
  color: inherit;
  font-size: 13px;
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 2px;
}
.body .t {
  white-space: pre-wrap;
  word-break: break-word;
  line-height: 1.4;
}
.done .t {
  color: #c6c1b6;
  text-decoration: line-through;
}
.done .body {
  color: #c6c1b6;
}
.tag {
  font-size: 10px;
  border-radius: 99px;
  padding: 0 6px;
  background: var(--butter);
  color: var(--butter-ink);
  margin-left: 4px;
}
.tag.over {
  background: #ffe3cf;
  color: #c1732d;
}
.rtag {
  font-size: 10px;
  border-radius: 99px;
  padding: 0 6px;
  background: #fff3dd;
  color: #a8732a;
  margin-left: 4px;
  white-space: nowrap;
}
.wnote {
  display: block;
  width: 100%;
  text-align: left;
  background: #fffdf8;
  border: 1px solid #f2ece0;
  border-radius: 10px;
  padding: 7px 9px;
  font-size: 12px;
  line-height: 1.55;
  color: #6e6b62;
  white-space: pre-wrap;
  word-break: break-word;
  margin-top: 5px;
}
.empty {
  color: var(--muted);
  font-size: 12px;
  text-align: center;
  padding: 30px 0;
  margin: 0;
}
.wfoot {
  flex: none;
  font-size: 11px;
  color: #b3ac9d;
  text-align: center;
  margin-top: 6px;
  border-top: 1px dashed #efe9dd;
  padding-top: 8px;
}

.quick-add {
  display: flex;
  align-items: center;
  gap: 7px;
  padding: 6px 0;
  border-bottom: 1px dashed #f3eee4;
}
.quick-add .qd {
  width: 8px;
  height: 8px;
  border-radius: 50%;
  flex: none;
}
.quick-add.todo .qd {
  background: #7fa650;
}
.quick-add.note .qd {
  background: #f29b4b;
}
.quick-input {
  flex: 1;
  min-width: 0;
  border: 1px solid #ede7da;
  background: #fffdf9;
  border-radius: 8px;
  padding: 5px 8px;
  font-size: 12px;
  color: #5b584f;
  font-family: inherit;
  outline: none;
  user-select: text;
}
.quick-input:focus {
  border-color: var(--mint-deep);
}
.body.editing,
.wnote.editing {
  cursor: default;
}
.edit-input {
  width: 100%;
  min-height: 34px;
  resize: vertical;
  line-height: 1.5;
  font-size: 13px;
  white-space: pre-wrap;
}
.note-edit {
  min-height: 64px;
  font-size: 12px;
}
</style>
