<script setup lang="ts">
import { computed } from 'vue'
import { useProfileStore } from '../stores/profile'

const emit = defineEmits<{ (e: 'open'): void }>()
const store = useProfileStore()

const level = computed(() => store.profile?.level ?? 1)
const titleName = computed(() => store.currentTitleName)
const isMax = computed(() => store.profile?.is_max_level ?? false)
const ratio = computed(() => `${Math.round(store.progress * 100)}%`)
</script>

<template>
  <button type="button" class="level" title="查看等级与称号" @click="emit('open')">
    <span class="lvl-dot">{{ level }}</span>
    <span class="lvl-name">Lv.{{ level }} {{ titleName }}</span>
    <span class="lvl-bar"><i :style="{ width: ratio }"></i></span>
    <span v-if="isMax" class="max">已满级</span>
  </button>
</template>

<style scoped>
.level {
  display: flex;
  align-items: center;
  gap: 8px;
  background: #fff;
  border: 1px solid var(--line);
  border-radius: 999px;
  padding: 5px 14px 5px 8px;
  box-shadow: var(--shadow);
  font-family: inherit;
  color: var(--ink);
}
.lvl-dot {
  width: 26px;
  height: 26px;
  border-radius: 50%;
  background: var(--mint);
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 13px;
  font-weight: 700;
  color: #3e8c68;
}
.lvl-name {
  font-size: var(--fs-small);
  font-weight: 600;
}
.lvl-bar {
  width: 64px;
  height: 6px;
  border-radius: 99px;
  background: #efeade;
  overflow: hidden;
  display: block;
}
.lvl-bar i {
  display: block;
  height: 100%;
  background: var(--mint-deep);
  border-radius: 99px;
  transition: width 0.3s;
}
.max {
  font-size: 11px;
  color: var(--mint-ink);
  background: var(--mint);
  border-radius: 99px;
  padding: 1px 6px;
}
</style>
