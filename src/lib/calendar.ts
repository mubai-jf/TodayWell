import type { Entry } from '../types'
import { pad2 } from './date'

export function monthGrid(year: number, month: number): string[][] {
  const first = new Date(year, month - 1, 1)
  const mondayOffset = (first.getDay() + 6) % 7
  const start = new Date(year, month - 1, 1 - mondayOffset)
  const weeks: string[][] = []
  for (let w = 0; w < 6; w++) {
    const row: string[] = []
    for (let d = 0; d < 7; d++) {
      const cur = new Date(start.getFullYear(), start.getMonth(), start.getDate() + w * 7 + d)
      row.push(`${cur.getFullYear()}-${pad2(cur.getMonth() + 1)}-${pad2(cur.getDate())}`)
    }
    weeks.push(row)
  }
  return weeks
}

export function countByDate(entries: Entry[]): Record<string, number> {
  const counts: Record<string, number> = {}
  for (const e of entries) {
    if (e.deleted_at !== null) continue
    counts[e.date] = (counts[e.date] ?? 0) + 1
  }
  return counts
}

export interface KindCounts {
  todo: number
  done: number
  note: number
}

export function countKindsByDate(entries: Entry[]): Record<string, KindCounts> {
  const counts: Record<string, KindCounts> = {}
  for (const e of entries) {
    if (e.deleted_at !== null) continue
    const cur = counts[e.date] ?? (counts[e.date] = { todo: 0, done: 0, note: 0 })
    if (e.kind === 'todo') {
      cur.todo += 1
      if (e.done_at !== null) cur.done += 1
    } else {
      cur.note += 1
    }
  }
  return counts
}
