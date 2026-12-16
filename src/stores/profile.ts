import { defineStore } from 'pinia'
import { api } from '../api'
import type { ProfileState, Title } from '../types'

export const useProfileStore = defineStore('profile', {
  state: () => ({
    profile: null as ProfileState | null,
    levelUpToast: null as { level: number; new_titles: Title[] } | null,
  }),
  getters: {
    progress(state): number {
      const p = state.profile
      if (!p) return 0
      if (p.is_max_level) return 1
      const span = p.next_level_xp - p.level_start_xp
      if (span <= 0) return 1
      return Math.min(1, Math.max(0, (p.xp - p.level_start_xp) / span))
    },
    currentTitleName(state): string {
      const p = state.profile
      if (!p) return '小芽芽'
      return p.titles.find((t) => t.id === p.current_title_id)?.name ?? '小芽芽'
    },
  },
  actions: {
    async init() {
      this.profile = await api.profile.get()
      await api.profile.onChanged((s) => {
        this.profile = s
      })
      await api.profile.onLevelUp((payload) => {
        this.levelUpToast = { level: payload.level, new_titles: payload.new_titles }
      })
    },
    async selectTitle(titleId: string) {
      this.profile = await api.profile.setTitle(titleId)
    },
    dismissLevelUp() {
      this.levelUpToast = null
    },
  },
})
