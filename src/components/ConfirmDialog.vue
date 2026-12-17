<script setup lang="ts">
withDefaults(defineProps<{ message: string; confirmText?: string; cancelText?: string }>(), {
  confirmText: '确定',
  cancelText: '取消',
})
const emit = defineEmits<{ (e: 'confirm'): void; (e: 'cancel'): void }>()
</script>

<template>
  <div class="confirm-mask" @click.self.stop="emit('cancel')">
    <div class="confirm-card" role="alertdialog" aria-modal="true">
      <p class="confirm-msg">{{ message }}</p>
      <div class="confirm-actions">
        <button type="button" class="pill ghost" @click="emit('cancel')">{{ cancelText }}</button>
        <button type="button" class="pill pink" @click="emit('confirm')">{{ confirmText }}</button>
      </div>
    </div>
  </div>
</template>

<style scoped>
.confirm-mask {
  position: fixed;
  inset: 0;
  background: rgba(74, 74, 66, 0.18);
  display: flex;
  align-items: center;
  justify-content: center;
  z-index: 80;
  padding: 24px;
}
.confirm-card {
  width: 300px;
  max-width: 100%;
  background: #fff;
  border: 1px solid var(--line);
  border-radius: 16px;
  box-shadow: var(--shadow);
  padding: 18px 20px 14px;
}
.confirm-msg {
  margin: 0 0 16px;
  font-size: 14px;
  color: var(--ink);
  line-height: 1.6;
}
.confirm-actions {
  display: flex;
  justify-content: flex-end;
  gap: 8px;
}
</style>
