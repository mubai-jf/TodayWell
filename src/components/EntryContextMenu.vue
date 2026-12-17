<script setup lang="ts">
defineProps<{ x: number; y: number }>()
const emit = defineEmits<{
  (e: 'select', kind: 'todo' | 'note'): void
  (e: 'close'): void
}>()
</script>

<template>
  <div
    class="ctx-mask"
    @pointerdown="emit('close')"
    @contextmenu.prevent="emit('close')"
  ></div>
  <div class="ctx-menu" :style="{ left: x + 'px', top: y + 'px' }" @contextmenu.prevent>
    <button type="button" class="ctx-item todo" @click="emit('select', 'todo')">
      <span class="ctx-ico">＋</span>新增待办
    </button>
    <button type="button" class="ctx-item note" @click="emit('select', 'note')">
      <span class="ctx-ico">＋</span>新增备注
    </button>
  </div>
</template>

<style scoped>
.ctx-mask {
  position: fixed;
  inset: 0;
  z-index: 88;
}
.ctx-menu {
  position: fixed;
  z-index: 89;
  width: 150px;
  background: #fffdf9;
  border: 1px solid var(--line);
  border-radius: 14px;
  box-shadow: 0 6px 18px rgba(120, 100, 60, 0.14);
  padding: 6px;
  display: flex;
  flex-direction: column;
  gap: 2px;
}
.ctx-item {
  display: flex;
  align-items: center;
  gap: 9px;
  border: none;
  background: transparent;
  border-radius: 10px;
  padding: 7px 9px;
  font-family: inherit;
  font-size: var(--fs-small);
  line-height: 1.2;
  color: var(--ink);
  cursor: pointer;
  text-align: left;
}
.ctx-ico {
  width: 22px;
  height: 22px;
  border-radius: 7px;
  flex: none;
  display: inline-flex;
  align-items: center;
  justify-content: center;
  font-size: 14px;
  font-weight: 700;
  line-height: 1;
}
.ctx-item.todo .ctx-ico {
  background: #e5f1cd;
  color: #557426;
}
.ctx-item.note .ctx-ico {
  background: #ffe2c4;
  color: #a9560f;
}
.ctx-item.todo:hover {
  background: #f4f9ec;
}
.ctx-item.note:hover {
  background: #fff4e9;
}
</style>
