import { ref } from 'vue'
import data2026 from '../data/holidays/2026.json'

export type DayMark =
  | { type: 'holiday'; name: string }
  | { type: 'workday' }
  | { type: 'weekend' }
  | { type: 'normal' }

export interface HolidayYear {
  year: number
  holidays: Record<string, string>
  workdays: string[]
}

const STATIC_YEARS: Record<string, HolidayYear> = {
  '2026': data2026 as HolidayYear,
}

const memory: Record<string, HolidayYear> = {}
const inflight = new Map<number, Promise<boolean>>()

/** 年份节假日数据更新时递增，供界面 computed 依赖以触发重算 */
export const holidaysVersion = ref(0)

/** 注册某年的节假日数据（网络加载成功后调用 / 供测试注入） */
export function registerYearData(data: HolidayYear): void {
  memory[String(data.year)] = data
  holidaysVersion.value++
}

function storageKey(year: number): string {
  return `tw-holiday-year-${year}`
}

function loadFromStorage(year: number): HolidayYear | null {
  try {
    if (typeof localStorage === 'undefined') return null
    const raw = localStorage.getItem(storageKey(year))
    if (!raw) return null
    const parsed = JSON.parse(raw) as Partial<HolidayYear>
    if (parsed && typeof parsed.year === 'number' && parsed.holidays && Array.isArray(parsed.workdays)) {
      return parsed as HolidayYear
    }
  } catch {
    /* 忽略损坏缓存 */
  }
  return null
}

function yearData(year: string): HolidayYear | null {
  if (STATIC_YEARS[year]) return STATIC_YEARS[year]
  if (memory[year]) return memory[year]
  const stored = loadFromStorage(Number(year))
  if (stored) {
    memory[year] = stored
    return stored
  }
  return null
}

export function hasYearData(year: number): boolean {
  return yearData(String(year)) !== null
}

/** 解析 holiday-cn 格式 JSON（{ days: [{ name, date, isOffDay }] }） */
export function parseHolidayCn(raw: unknown, year: number): HolidayYear | null {
  if (!raw || typeof raw !== 'object') return null
  const days = (raw as { days?: unknown }).days
  if (!Array.isArray(days)) return null
  const holidays: Record<string, string> = {}
  const workdays: string[] = []
  for (const item of days) {
    if (!item || typeof item !== 'object') continue
    const { name, date, isOffDay } = item as Record<string, unknown>
    if (typeof date !== 'string' || !/^\d{4}-\d{2}-\d{2}$/.test(date)) continue
    if (!date.startsWith(`${year}-`)) continue
    if (typeof name !== 'string' || !name.trim()) continue
    if (isOffDay === true) holidays[date] = name.trim()
    else if (isOffDay === false) workdays.push(date)
  }
  if (Object.keys(holidays).length === 0 && workdays.length === 0) return null
  return { year, holidays, workdays }
}

/**
 * 确保某年的节假日数据可用；本地没有时联网拉取并缓存（内存 + localStorage）。
 * 返回是否可用（成功加载或已有数据）。
 */
export async function ensureYearData(year: number): Promise<boolean> {
  if (yearData(String(year))) return true
  const existing = inflight.get(year)
  if (existing) return existing
  const task = (async () => {
    try {
      const res = await fetch(
        `https://raw.githubusercontent.com/NateScarlet/holiday-cn/master/${year}.json`,
        { cache: 'no-store' },
      )
      if (!res.ok) return false
      const raw: unknown = await res.json()
      const data = parseHolidayCn(raw, year)
      if (!data) return false
      memory[String(year)] = data
      try {
        if (typeof localStorage !== 'undefined') {
          localStorage.setItem(storageKey(year), JSON.stringify(data))
        }
      } catch {
        /* 存储失败不影响本次使用 */
      }
      holidaysVersion.value++
      return true
    } catch {
      return false
    } finally {
      inflight.delete(year)
    }
  })()
  inflight.set(year, task)
  return task
}

function weekdayOf(dateStr: string): number {
  const [y, m, d] = dateStr.split('-').map(Number)
  return new Date(y, m - 1, d).getDay()
}

export function dayMark(dateStr: string): DayMark {
  const year = dateStr.slice(0, 4)
  const data = yearData(year)
  if (data) {
    const name = data.holidays[dateStr]
    if (name) return { type: 'holiday', name }
    if (data.workdays.includes(dateStr)) return { type: 'workday' }
  }
  const dow = weekdayOf(dateStr)
  if (dow === 0 || dow === 6) return { type: 'weekend' }
  return { type: 'normal' }
}

export function isRestDay(dateStr: string): boolean {
  const mark = dayMark(dateStr)
  return mark.type === 'holiday' || mark.type === 'weekend'
}
