<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch } from 'vue'
import type { UnlistenFn } from '@tauri-apps/api/event'
import type { Entry } from '../types'
import { api } from '../api'
import { useEntriesStore } from '../stores/entries'
import { dayMark, isRestDay } from '../lib/holidays'
import { overdueSourceLabel, reminderLabel } from '../lib/todos'
import { randomEncourage, restDayEncourage } from '../lib/quotes'
import TodoForm from '../components/TodoForm.vue'
import NoteForm from '../components/NoteForm.vue'
import EntryContextMenu from '../components/EntryContextMenu.vue'

const store = useEntriesStore()
const emit = defineEmits<{ (e: 'collapse'): void }>()
const WEEK = ['日', '一', '二', '三', '四', '五', '六']

const todoModal = ref(false)
const noteModal = ref(false)
const editingTodo = ref<Entry | null>(null)
const editingNote = ref<Entry | null>(null)

const dateTitle = computed(() => {
  const [y, m, d] = store.selectedDate.split('-').map(Number)
  const wd = WEEK[new Date(y, m - 1, d).getDay()]
  return `${m}月${d}日 星期${wd}`
})

const holidayTag = computed(() => {
  const mark = dayMark(store.selectedDate)
  if (mark.type === 'holiday') return { text: mark.name, cls: 'hol' }
  if (mark.type === 'workday') return { text: '调休补班', cls: 'over' }
  return null
})

const displayOverdue = computed<Entry[]>(() => {
  if (store.selectedDate === store.today) return store.overdueTodos
  if (store.selectedDate < store.today) {
    return store.dayEntries.filter((e) => e.kind === 'todo' && e.done_at === null)
  }
  return []
})
const overdueIds = computed(() => new Set(displayOverdue.value.map((e) => e.id)))
const pendingTodos = computed(() =>
  store.dayEntries.filter(
    (e) => e.kind === 'todo' && e.done_at === null && !overdueIds.value.has(e.id),
  ),
)
const doneTodos = computed(() =>
  store.dayEntries.filter((e) => e.kind === 'todo' && e.done_at !== null),
)
const notes = computed(() => store.dayEntries.filter((e) => e.kind === 'note'))

function openNewTodo() {
  editingTodo.value = null
  todoModal.value = true
}
function openEditTodo(e: Entry) {
  editingTodo.value = e
  todoModal.value = true
}
function openNewNote() {
  editingNote.value = null
  noteModal.value = true
}
function openEditNote(e: Entry) {
  editingNote.value = e
  noteModal.value = true
}

const ctxMenu = ref<{ x: number; y: number } | null>(null)

function openCtxMenu(e: MouseEvent) {
  const target = e.target as HTMLElement | null
  if (
    todoModal.value ||
    noteModal.value ||
    target?.closest('input, textarea, [contenteditable="true"], .ctx-menu, .ctx-mask')
  ) {
    return
  }
  e.preventDefault()
  ctxMenu.value = {
    x: Math.max(8, Math.min(e.clientX, window.innerWidth - 158)),
    y: Math.max(8, Math.min(e.clientY, window.innerHeight - 96)),
  }
}

function closeCtxMenu() {
  ctxMenu.value = null
}

function createFromMenu(kind: 'todo' | 'note') {
  ctxMenu.value = null
  if (kind === 'todo') openNewTodo()
  else openNewNote()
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

const groupCollapsed = ref<Record<GroupKey, boolean>>(loadGroupCollapsed())

function toggleGroup(key: GroupKey) {
  groupCollapsed.value[key] = !groupCollapsed.value[key]
  try {
    if (typeof localStorage !== 'undefined') {
      localStorage.setItem(GROUP_COLLAPSED_KEY, JSON.stringify(groupCollapsed.value))
    }
  } catch {
    /* 忽略存储失败 */
  }
}

const encourage = ref<string | null>(null)
let encourageTimer: number | undefined
let unlistenFocus: UnlistenFn | undefined
const scrollingPanel = ref(false)
let scrollHideTimer: number | undefined

function onPanelScroll() {
  scrollingPanel.value = true
  if (scrollHideTimer !== undefined) window.clearTimeout(scrollHideTimer)
  scrollHideTimer = window.setTimeout(() => {
    scrollingPanel.value = false
  }, 600)
}

watch(
  () => store.createRequest,
  (req) => {
    if (!req) return
    const { date, kind } = req
    store.clearCreateRequest()
    // selectDate 会立即同步更新 selectedDate，先弹窗再异步加载数据，避免加载异常阻塞弹窗
    void store.selectDate(date).catch(() => {})
    if (kind === 'note') {
      editingNote.value = null
      noteModal.value = true
    } else {
      editingTodo.value = null
      todoModal.value = true
    }
  },
)

onMounted(async () => {
  unlistenFocus = await api.app.onFocusEntry(async (payload) => {
    if (payload.date) await store.selectDate(payload.date)
    if (payload.entryId) {
      const target = store.dayEntries.find((e) => e.id === payload.entryId)
      if (target) {
        if (target.kind === 'note') {
          editingNote.value = target
          noteModal.value = true
        } else {
          editingTodo.value = target
          todoModal.value = true
        }
      }
      return
    }
    if (payload.kind === 'note') {
      editingNote.value = null
      noteModal.value = true
    } else if (payload.kind === 'todo') {
      editingTodo.value = null
      todoModal.value = true
    }
  })
})

onUnmounted(() => {
  if (encourageTimer !== undefined) window.clearTimeout(encourageTimer)
  if (scrollHideTimer !== undefined) window.clearTimeout(scrollHideTimer)
  unlistenFocus?.()
})

function showEncourage(text: string) {
  encourage.value = text
  if (encourageTimer !== undefined) window.clearTimeout(encourageTimer)
  encourageTimer = window.setTimeout(() => {
    encourage.value = null
  }, 2500)
}

function onSaved(info: { entry: Entry; created: boolean }) {
  if (info.entry.date !== store.selectedDate) {
    void store.selectDate(info.entry.date)
  }
  if (!info.created) return
  if (isRestDay(info.entry.date)) {
    showEncourage(restDayEncourage())
  }
}

async function toggleDone(e: Entry) {
  const markingDone = e.done_at === null
  await store.setDone(e.id, markingDone)
  if (markingDone) {
    showEncourage(randomEncourage())
  }
}
</script>

<template>
  <aside class="day-panel card" @contextmenu="openCtxMenu">
    <header class="panel-head">
      <h3>
        {{ dateTitle }}
        <span v-if="holidayTag" class="tag" :class="holidayTag.cls">{{ holidayTag.text }}</span>
      </h3>
      <span class="head-right">
        <span class="hint">{{ store.selectedDate === store.today ? '今天' : '已选' }}</span>
        <button type="button" class="collapse-btn" title="收起小本本" @click="emit('collapse')">
          ›
        </button>
      </span>
    </header>

    <div
      class="panel-body"
      :class="{ scrolling: scrollingPanel }"
      @scroll.passive="onPanelScroll"
    >
      <section v-if="displayOverdue.length > 0" class="group overdue">
        <button type="button" class="group-title group-toggle" @click="toggleGroup('overdue')">
          <span class="g-arrow" :class="{ collapsed: groupCollapsed.overdue }">▾</span>
          逾期待办
          <span class="g-count">{{ displayOverdue.length }}</span>
        </button>
        <div v-show="!groupCollapsed.overdue">
          <div v-for="e in displayOverdue" :key="e.id" class="item">
            <button
              type="button"
              class="chk"
              :class="{ on: e.done_at !== null }"
              :aria-label="e.done_at === null ? '完成' : '取消完成'"
              @click="toggleDone(e)"
            >
              <span v-if="e.done_at !== null">✓</span>
            </button>
            <button type="button" class="item-body" @click="openEditTodo(e)">
              <span class="t">{{ e.title }}</span>
              <span class="tag over">{{ overdueSourceLabel(e.date, store.today, e.time) }}</span>
              <span v-if="e.reminder_at !== null" class="remind-tag" title="到点提醒">
                🔔 {{ reminderLabel(e.reminder_at, e.date) }}
              </span>
            </button>
          </div>
        </div>
      </section>

      <section v-if="pendingTodos.length > 0" class="group">
        <button type="button" class="group-title group-toggle" @click="toggleGroup('todo')">
          <span class="g-arrow" :class="{ collapsed: groupCollapsed.todo }">▾</span>
          待办
          <span class="g-count">{{ pendingTodos.length }}</span>
        </button>
        <div v-show="!groupCollapsed.todo">
          <div v-for="e in pendingTodos" :key="e.id" class="item">
            <button
              type="button"
              class="chk"
              :class="{ on: e.done_at !== null }"
              aria-label="完成"
              @click="toggleDone(e)"
            >
              <span v-if="e.done_at !== null">✓</span>
            </button>
            <button type="button" class="item-body" @click="openEditTodo(e)">
              <span class="t">{{ e.title }}</span>
              <span v-if="e.time" class="tag">{{ e.time }}</span>
              <span v-if="e.reminder_at !== null" class="remind-tag" title="到点提醒">
                🔔 {{ reminderLabel(e.reminder_at, e.date) }}
              </span>
            </button>
          </div>
        </div>
      </section>

      <section v-if="doneTodos.length > 0" class="group">
        <button type="button" class="group-title group-toggle" @click="toggleGroup('done')">
          <span class="g-arrow" :class="{ collapsed: groupCollapsed.done }">▾</span>
          已完成
          <span class="g-count">{{ doneTodos.length }}</span>
        </button>
        <div v-show="!groupCollapsed.done">
          <div v-for="e in doneTodos" :key="e.id" class="item done">
            <button type="button" class="chk on" aria-label="取消完成" @click="toggleDone(e)">✓</button>
            <button type="button" class="item-body" @click="openEditTodo(e)">
              <span class="t">{{ e.title }}</span>
              <span v-if="e.reminder_at !== null" class="remind-tag" title="到点提醒">
                🔔 {{ reminderLabel(e.reminder_at, e.date) }}
              </span>
            </button>
          </div>
        </div>
      </section>

      <section v-if="notes.length > 0" class="group">
        <button type="button" class="group-title group-toggle" @click="toggleGroup('note')">
          <span class="g-arrow" :class="{ collapsed: groupCollapsed.note }">▾</span>
          备注
          <span class="g-count">{{ notes.length }}</span>
        </button>
        <div v-show="!groupCollapsed.note">
          <button
            v-for="e in notes"
            :key="e.id"
            type="button"
            class="note"
            @click="openEditNote(e)"
          >
            {{ e.content }}
          </button>
        </div>
      </section>

      <p v-if="store.dayEntries.length === 0 && displayOverdue.length === 0" class="empty">
        今天还没有记录，点「＋」记下第一条吧
      </p>
    </div>

    <footer class="panel-actions">
      <button type="button" class="pill p-todo" @click="openNewTodo">＋ 待办</button>
      <button type="button" class="pill p-note" @click="openNewNote">＋ 备注</button>
    </footer>

    <Transition name="pop">
      <span v-if="encourage" class="encourage-pop">{{ encourage }}</span>
    </Transition>

    <EntryContextMenu
      v-if="ctxMenu"
      :x="ctxMenu.x"
      :y="ctxMenu.y"
      @close="closeCtxMenu"
      @select="createFromMenu"
    />

    <TodoForm
      v-if="todoModal"
      :entry="editingTodo"
      :date="store.selectedDate"
      @close="todoModal = false"
      @saved="onSaved"
    />
    <NoteForm
      v-if="noteModal"
      :entry="editingNote"
      :date="store.selectedDate"
      @close="noteModal = false"
      @saved="onSaved"
    />
  </aside>
</template>

<style scoped>
.day-panel {
  display: flex;
  flex-direction: column;
  min-height: 0;
  height: 100%;
  padding: 16px 18px;
}
.panel-head {
  display: flex;
  justify-content: space-between;
  align-items: center;
  margin-bottom: 6px;
  flex: none;
}
.panel-head h3 {
  font-size: var(--fs-heading);
  margin: 0;
  display: flex;
  align-items: center;
  gap: 6px;
}
.hint {
  font-size: var(--fs-tiny);
  color: var(--muted);
}
.head-right {
  display: flex;
  align-items: center;
  gap: 8px;
}
.collapse-btn {
  width: 24px;
  height: 24px;
  border-radius: 50%;
  border: 1px solid var(--line);
  background: #fff;
  color: #8d8a80;
  font-size: 14px;
  line-height: 1;
  padding: 0;
  display: inline-flex;
  align-items: center;
  justify-content: center;
}
.collapse-btn:hover {
  background: #f4faf6;
}
.tag {
  display: inline-block;
  font-size: var(--fs-tiny);
  border-radius: 99px;
  padding: 1px 7px;
  background: var(--butter);
  color: var(--butter-ink);
  margin-left: 4px;
}
.tag.hol {
  background: #ffe4e4;
  color: var(--holiday-ink);
}
.tag.over {
  background: #ffe3cf;
  color: #c1732d;
}
.panel-body {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  padding-right: 4px;
  scrollbar-width: thin;
  scrollbar-color: transparent transparent;
  overscroll-behavior: contain;
}
.panel-body.scrolling {
  scrollbar-color: rgba(150, 140, 120, 0.45) transparent;
}
.panel-body::-webkit-scrollbar {
  width: 6px;
}
.panel-body::-webkit-scrollbar-track {
  background: transparent;
}
.panel-body::-webkit-scrollbar-thumb {
  background: transparent;
  border-radius: 99px;
  transition: background 0.2s;
}
.panel-body.scrolling::-webkit-scrollbar-thumb {
  background: rgba(150, 140, 120, 0.45);
}
.group {
  margin-top: 8px;
}
.group-title {
  font-size: var(--fs-tiny);
  color: var(--muted);
  margin: 4px 0 2px;
}
.group-toggle {
  display: flex;
  align-items: center;
  gap: 4px;
  border: none;
  background: transparent;
  padding: 2px 0;
  cursor: pointer;
  font-family: inherit;
}
.group-toggle:hover {
  color: var(--ink);
}
.g-arrow {
  display: inline-block;
  font-size: 10px;
  transition: transform 0.15s;
}
.g-arrow.collapsed {
  transform: rotate(-90deg);
}
.g-count {
  color: #b8b2a5;
}
.item {
  display: flex;
  align-items: flex-start;
  gap: 10px;
  padding: 9px 0;
  border-bottom: 1px dashed #f3eee4;
}
.item:last-child {
  border-bottom: none;
}
.chk {
  width: 18px;
  height: 18px;
  border-radius: 6px;
  border: 1.5px solid #d9d3c5;
  background: #fff;
  flex: none;
  margin-top: 1px;
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 11px;
  color: #fff;
  padding: 0;
}
.chk.on {
  background: var(--mint-deep);
  border-color: var(--mint-deep);
}
.item-body {
  flex: 1;
  border: none;
  background: transparent;
  text-align: left;
  padding: 0;
  font-size: var(--fs-body);
  color: inherit;
  display: flex;
  align-items: center;
  flex-wrap: wrap;
  gap: 2px;
}
.item-body .t {
  white-space: pre-wrap;
  word-break: break-word;
  line-height: 1.5;
}
.done .t {
  color: #c6c1b6;
  text-decoration: line-through;
}
.done .item-body {
  color: #c6c1b6;
}
.bell {
  font-size: 12px;
  color: #cdb98a;
  margin-left: 4px;
}
.remind-tag {
  display: inline-flex;
  align-items: center;
  gap: 2px;
  font-size: var(--fs-tiny);
  color: #a8732a;
  background: #fff3dd;
  border-radius: 99px;
  padding: 1px 7px;
  margin-left: 4px;
  white-space: nowrap;
}
.note {
  display: block;
  width: 100%;
  text-align: left;
  background: #fffdf8;
  border: 1px solid #f2ece0;
  border-radius: 12px;
  padding: 10px 12px;
  font-size: var(--fs-small);
  line-height: 1.7;
  color: #6e6b62;
  white-space: pre-wrap;
  word-break: break-word;
  margin-bottom: 8px;
  font-family: inherit;
}
.empty {
  color: var(--muted);
  font-size: var(--fs-tiny);
  text-align: center;
  padding: 28px 0;
}
.panel-actions {
  flex: none;
  display: flex;
  gap: 8px;
  margin-top: 12px;
  padding-top: 10px;
  border-top: 1px dashed #f3eee4;
}
.panel-actions .pill {
  padding: 7px 14px;
  font-size: var(--fs-small);
  flex: none;
  white-space: nowrap;
}
.encourage-pop {
  position: fixed;
  top: 70px;
  left: 50%;
  transform: translateX(-50%);
  z-index: 65;
  background: #fff;
  border: 1px solid var(--line);
  border-radius: 999px;
  padding: 8px 18px;
  font-size: var(--fs-small);
  color: var(--mint-ink);
  box-shadow: var(--shadow);
  pointer-events: none;
  white-space: nowrap;
}
.pop-enter-active,
.pop-leave-active {
  transition: opacity 0.3s, transform 0.3s;
}
.pop-enter-from,
.pop-leave-to {
  opacity: 0;
  transform: translate(-50%, -8px);
}
.day-panel {
  position: relative;
}
</style>
