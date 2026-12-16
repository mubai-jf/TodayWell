import { describe, expect, it } from 'vitest'
import { countByDate, countKindsByDate, monthGrid } from './calendar'
import type { Entry } from '../types'

function entry(partial: Partial<Entry>): Entry {
  return {
    id: 'x',
    kind: 'todo',
    date: '2026-12-16',
    time: null,
    title: 't',
    content: '',
    reminder_at: null,
    reminder_fired: 0,
    done_at: null,
    xp_awarded_at: null,
    deleted_at: null,
    created_at: 1,
    updated_at: 1,
    ...partial,
  }
}

describe('monthGrid', () => {
  it('starts on Monday and pads adjacent months', () => {
    const grid = monthGrid(2026, 12) // 2026-12-01 is Tuesday
    expect(grid).toHaveLength(6)
    grid.forEach((row) => expect(row).toHaveLength(7))
    expect(grid[0][0]).toBe('2026-11-30')
    expect(grid[0][1]).toBe('2026-12-01')
    expect(grid[5][6]).toBe('2027-01-10')
  })

  it('handles leap year february', () => {
    const grid = monthGrid(2028, 2)
    const flat = grid.flat()
    expect(flat).toContain('2028-02-29')
    expect(flat.filter((d) => d.startsWith('2028-02-')).length).toBe(29)
  })
})

describe('countByDate', () => {
  it('aggregates by date excluding deleted', () => {
    const counts = countByDate([
      entry({ id: 'a', date: '2026-12-16' }),
      entry({ id: 'b', date: '2026-12-16', kind: 'note', content: 'n' }),
      entry({ id: 'c', date: '2026-12-17', deleted_at: 5 }),
    ])
    expect(counts).toEqual({ '2026-12-16': 2 })
  })

  it('counts todos and notes separately per date', () => {
    const counts = countKindsByDate([
      entry({ id: 'a', date: '2026-12-16', kind: 'todo' }),
      entry({ id: 'b', date: '2026-12-16', kind: 'todo', done_at: 10 }),
      entry({ id: 'c', date: '2026-12-16', kind: 'note', content: 'n' }),
      entry({ id: 'd', date: '2026-12-17', deleted_at: 5 }),
    ])
    expect(counts).toEqual({ '2026-12-16': { todo: 2, done: 1, note: 1 } })
  })
})
