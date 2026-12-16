<script setup lang="ts">
import { computed } from 'vue'
import { useProfileStore } from '../stores/profile'

const emit = defineEmits<{ (e: 'close'): void }>()
const store = useProfileStore()

const p = computed(() => store.profile)
const level = computed(() => p.value?.level ?? 1)
const titleName = computed(() => store.currentTitleName)
const ratio = computed(() => `${Math.round(store.progress * 100)}%`)
const quotaExhausted = computed(
  () => !!p.value && p.value.weekly_done_count >= p.value.weekly_limit,
)
const remainXp = computed(() => {
  if (!p.value || p.value.is_max_level) return 0
  return Math.max(0, p.value.next_level_xp - p.value.xp)
})

function isUnlocked(id: string): boolean {
  return !!p.value?.unlocked_title_ids.includes(id)
}

async function pick(id: string) {
  if (!isUnlocked(id)) return
  await store.selectTitle(id)
}
</script>

<template>
  <div class="modal-mask" @click.self="emit('close')">
    <div v-if="p" class="levelbox">
      <div class="lvhead">
        <span class="big">Lv.{{ level }} {{ titleName }}</span>
        <span class="small">总经验 {{ p.xp }}</span>
      </div>
      <div class="barwrap"><i :style="{ width: ratio }"></i></div>
      <div class="lvhead sub">
        <span>Lv.{{ level }} {{ titleName }}</span>
        <span v-if="p.is_max_level">已满级</span>
        <span v-else>Lv.{{ level + 1 }} 还需 {{ remainXp }} 经验</span>
      </div>
      <div class="quota" :class="{ done: quotaExhausted }">
        <div class="quota-line">
          本周已完成待办计经验：{{ p.weekly_done_count }}/{{ p.weekly_limit }} 次
        </div>
        <div class="quota-rule">
          完成待办 +10 经验（每周最多 {{ p.weekly_limit }} 次）· 每日首次记录 +5 经验
        </div>
        <div v-if="quotaExhausted" class="quota-warn">
          本周经验额度已用完，待办仍可正常完成，下周继续计经验
        </div>
      </div>
      <div class="chips">
        <button
          v-for="t in p.titles"
          :key="t.id"
          type="button"
          class="chip"
          :class="{ locked: !isUnlocked(t.id), sel: t.id === p.current_title_id }"
          :disabled="!isUnlocked(t.id)"
          :title="isUnlocked(t.id) ? `选择「${t.name}」` : `Lv.${t.min_level} 解锁`"
          @click="pick(t.id)"
        >
          <span class="chip-name">{{ t.name }}</span>
          <span class="chip-lv">Lv.{{ t.min_level }}</span>
          <span v-if="!isUnlocked(t.id)" class="lk">🔒</span>
        </button>
      </div>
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
.levelbox {
  width: 620px;
  max-width: 100%;
  background: #fff;
  border: 1px solid var(--line);
  border-radius: 20px;
  padding: 22px 24px;
  box-shadow: var(--shadow);
}
.lvhead {
  display: flex;
  justify-content: space-between;
  align-items: baseline;
  margin-bottom: 8px;
}
.lvhead .big {
  font-size: 22px;
  font-weight: 700;
}
.lvhead .small,
.lvhead.sub {
  font-size: 12px;
  color: var(--muted);
}
.lvhead.sub {
  margin-bottom: 6px;
}
.barwrap {
  height: 10px;
  border-radius: 99px;
  background: #f2ede3;
  overflow: hidden;
  margin: 8px 0 4px;
}
.barwrap i {
  display: block;
  height: 100%;
  background: linear-gradient(90deg, #a7dfc0, #6fc39a);
  border-radius: 99px;
  transition: width 0.3s;
}
.quota {
  font-size: 12px;
  color: #a58b4b;
  margin-bottom: 16px;
  line-height: 1.7;
}
.quota-line {
  font-weight: 600;
  color: #8a6a16;
}
.quota-rule {
  font-size: 11px;
  color: var(--muted);
}
.quota-warn {
  font-size: 11px;
  color: #c1732d;
  font-weight: 600;
}
.quota.done .quota-line {
  color: #c1732d;
}
.chips {
  display: grid;
  grid-template-columns: repeat(5, 1fr);
  gap: 10px;
}
.chip {
  border-radius: 12px;
  padding: 8px 4px;
  text-align: center;
  font-size: 13px;
  background: var(--mint);
  color: var(--mint-ink);
  font-weight: 600;
  position: relative;
  border: none;
  font-family: inherit;
  display: flex;
  flex-direction: column;
  align-items: center;
  justify-content: center;
  gap: 2px;
}
.chip-name {
  line-height: 1.3;
}
.chip-lv {
  font-size: 10px;
  font-weight: 500;
  opacity: 0.75;
  line-height: 1.2;
}
.chip.locked .chip-lv {
  color: #b5afa1;
  opacity: 1;
}
.chip.locked {
  background: #f5f1e9;
  color: #c6c1b6;
  font-weight: 500;
  cursor: default;
}
.chip.sel {
  outline: 2px solid var(--mint-deep);
  box-shadow: 0 0 0 4px #e7f6ee;
}
.chip .lk {
  position: absolute;
  right: 6px;
  top: 4px;
  font-size: 10px;
  color: #c6c1b6;
}
.btnrow {
  display: flex;
  justify-content: flex-end;
  margin-top: 16px;
}
.btnrow .pill {
  padding: 7px 14px;
  font-size: 13px;
}
</style>
