<script setup lang="ts">
import { onMounted, ref } from 'vue'
import type { Entry } from '../types'
import { useEntriesStore } from '../stores/entries'
import ConfirmDialog from './ConfirmDialog.vue'

const props = defineProps<{ entry?: Entry | null; date: string }>()
const emit = defineEmits<{
  (e: 'close'): void
  (e: 'saved', info: { entry: Entry; created: boolean }): void
}>()
const store = useEntriesStore()

const content = ref(props.entry?.content ?? '')
const error = ref('')
const contentEl = ref<HTMLTextAreaElement | null>(null)

onMounted(() => {
  contentEl.value?.focus()
})

async function save() {
  const text = content.value
  if (!text.trim()) {
    error.value = '写点什么再保存吧'
    return
  }
  error.value = ''
  try {
    if (props.entry) {
      const saved = await store.update(props.entry.id, { content: text })
      emit('saved', { entry: saved, created: false })
    } else {
      const saved = await store.create({ kind: 'note', date: props.date, content: text })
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
      <h3>{{ entry ? '编辑备注' : '新建备注' }}</h3>
      <label class="field">
        <span class="field-label-row">
          <span>内容</span>
          <span class="char-count">{{ content.length }}/2000</span>
        </span>
        <textarea
          ref="contentEl"
          v-model="content"
          class="input textarea"
          maxlength="2000"
          placeholder="记一点随想…"
        ></textarea>
      </label>
      <p v-if="error" class="error">{{ error }}</p>
      <div class="btnrow">
        <button v-if="entry" type="button" class="pill ghost danger" @click="remove">删除</button>
        <span style="flex: 1"></span>
        <button type="button" class="pill ghost" @click="emit('close')">取消</button>
        <button type="button" class="pill p-note" @click="save">保存</button>
      </div>
    </div>
    <ConfirmDialog
      v-if="showDeleteConfirm"
      message="确定删除这条备注吗？"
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
  margin-bottom: 4px;
  font-size: 12px;
  color: var(--muted);
}
.field > span {
  display: block;
  margin-bottom: 4px;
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
.textarea {
  min-height: 100px;
  min-width: 180px;
  max-width: 100%;
  line-height: 1.7;
  resize: both;
  white-space: pre-wrap;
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
