import { defineStore } from 'pinia'
import { api } from '../api'
import type { Entry, EntryInput, EntryPatch } from '../types'
import { nowTimeStr, parseDateParts, shiftMonth, todayStr } from '../lib/date'

export const useEntriesStore = defineStore('entries', {
  state: () => {
    const now = new Date()
    return {
      viewYear: now.getFullYear(),
      viewMonth: now.getMonth() + 1,
      selectedDate: todayStr(now),
      today: todayStr(now),
      monthEntries: [] as Entry[],
      dayEntries: [] as Entry[],
      overdueTodos: [] as Entry[],
      createRequest: null as { date: string; kind: 'todo' | 'note'; id: number } | null,
    }
  },
  actions: {
    async init() {
      const now = new Date()
      this.today = todayStr(now)
      this.viewYear = now.getFullYear()
      this.viewMonth = now.getMonth() + 1
      this.selectedDate = this.today
      await this.loadMonth()
      await this.loadDay()
      await api.entries.onChanged(() => {
        void this.reload()
      })
    },
    async loadMonth() {
      this.monthEntries = await api.entries.listMonth(this.viewYear, this.viewMonth)
    },
    async loadDay() {
      this.dayEntries = await api.entries.listByDate(this.selectedDate)
      this.overdueTodos =
        this.selectedDate === todayStr()
          ? await api.entries.listOverdue(this.selectedDate, nowTimeStr())
          : []
    },
    requestCreate(date: string, kind: 'todo' | 'note') {
      this.createRequest = { date, kind, id: Date.now() + Math.random() }
    },
    clearCreateRequest() {
      this.createRequest = null
    },
    async refreshOverdue() {
      this.today = todayStr()
      if (this.selectedDate !== this.today) {
        this.overdueTodos = []
        return
      }
      this.overdueTodos = await api.entries.listOverdue(this.today, nowTimeStr())
    },
    async reload() {
      this.today = todayStr()
      await this.loadMonth()
      await this.loadDay()
    },
    async selectDate(date: string) {
      this.selectedDate = date
      const { year, month } = parseDateParts(date)
      if (year !== this.viewYear || month !== this.viewMonth) {
        this.viewYear = year
        this.viewMonth = month
        await this.loadMonth()
      }
      await this.loadDay()
    },
    async setMonth(year: number, month: number) {
      this.viewYear = year
      this.viewMonth = month
      await this.loadMonth()
    },
    async prevMonth() {
      const prev = shiftMonth(this.viewYear, this.viewMonth, -1)
      await this.setMonth(prev.year, prev.month)
    },
    async nextMonth() {
      const next = shiftMonth(this.viewYear, this.viewMonth, 1)
      await this.setMonth(next.year, next.month)
    },
    async goToday() {
      const today = todayStr()
      const { year, month } = parseDateParts(today)
      const needMonth = year !== this.viewYear || month !== this.viewMonth
      this.today = today
      this.viewYear = year
      this.viewMonth = month
      this.selectedDate = today
      if (needMonth) await this.loadMonth()
      await this.loadDay()
    },
    async create(input: EntryInput) {
      const entry = await api.entries.create(input)
      await this.reload()
      return entry
    },
    async update(id: string, patch: EntryPatch) {
      const entry = await api.entries.update(id, patch)
      await this.reload()
      return entry
    },
    async remove(id: string) {
      await api.entries.remove(id)
      await this.reload()
    },
    async setDone(id: string, done: boolean) {
      await api.entries.setDone(id, done)
      await this.reload()
    },
  },
})
