import data2026 from '../data/holidays/2026.json'

export type DayMark =
  | { type: 'holiday'; name: string }
  | { type: 'workday' }
  | { type: 'weekend' }
  | { type: 'normal' }

interface HolidayYear {
  year: number
  holidays: Record<string, string>
  workdays: string[]
}

const YEARS: Record<string, HolidayYear> = {
  '2026': data2026 as HolidayYear,
}

function weekdayOf(dateStr: string): number {
  const [y, m, d] = dateStr.split('-').map(Number)
  return new Date(y, m - 1, d).getDay()
}

export function dayMark(dateStr: string): DayMark {
  const year = dateStr.slice(0, 4)
  const data = YEARS[year]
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
