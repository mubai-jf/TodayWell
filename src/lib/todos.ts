import type { Entry } from '../types'

function utcDay(dateStr: string): number {
  const [y, m, d] = dateStr.split('-').map(Number)
  return Date.UTC(y, m - 1, d)
}

function weekdayName(dateStr: string): string {
  const [y, m, d] = dateStr.split('-').map(Number)
  const names = ['日', '一', '二', '三', '四', '五', '六']
  return names[new Date(y, m - 1, d).getDay()]
}

export function overdueSourceLabel(
  dueDate: string,
  today: string,
  dueTime?: string | null,
): string {
  if (dueDate === today) {
    return dueTime ? `今天 ${dueTime} 到期` : '今天到期'
  }
  const [ty, tm, td] = today.split('-').map(Number)
  const todayDate = new Date(ty, tm - 1, td)
  const mondayOffset = (todayDate.getDay() + 6) % 7
  const weekStart = Date.UTC(ty, tm - 1, td - mondayOffset)
  const due = utcDay(dueDate)
  if (due >= weekStart && due < utcDay(today)) {
    return `周${weekdayName(dueDate)}到期`
  }
  const [, dm, dd] = dueDate.split('-').map(Number)
  return `${dm}月${dd}日到期`
}

export function pendingOverdue(overdue: Entry[], today: string): Entry[] {
  return overdue.filter((e) => e.kind === 'todo' && e.done_at === null && e.date < today)
}

export function isDone(e: Entry): boolean {
  return e.done_at !== null
}

function pad2(n: number): string {
  return n < 10 ? `0${n}` : String(n)
}

export function reminderLabel(
  reminderAt: number,
  dueDate: string,
  now: Date = new Date(),
): string {
  const d = new Date(reminderAt)
  const hm = `${pad2(d.getHours())}:${pad2(d.getMinutes())}`
  const dateStr = `${d.getFullYear()}-${pad2(d.getMonth() + 1)}-${pad2(d.getDate())}`
  if (dateStr === dueDate) return hm
  if (d.getFullYear() === now.getFullYear()) {
    return `${d.getMonth() + 1}月${d.getDate()}日 ${hm}`
  }
  return `${d.getFullYear()}年${d.getMonth() + 1}月${d.getDate()}日 ${hm}`
}
