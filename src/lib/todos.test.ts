import { describe, expect, it } from 'vitest'
import { isDone, overdueSourceLabel, pendingOverdue, reminderLabel } from './todos'
import type { Entry } from '../types'

function entry(partial: Partial<Entry>): Entry {
  return {
    id: 'x',
    kind: 'todo',
    date: '2026-12-14',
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

describe('overdueSourceLabel', () => {
  it('shows weekday label within the same natural week', () => {
    // 2026-12-14 Monday, 2026-12-16 Wednesday
    expect(overdueSourceLabel('2026-12-14', '2026-12-16')).toBe('周一到期')
    expect(overdueSourceLabel('2026-12-15', '2026-12-16')).toBe('周二到期')
  })

  it('shows today label with optional time for same-day overdue', () => {
    expect(overdueSourceLabel('2026-12-16', '2026-12-16', '09:00')).toBe('今天 09:00 到期')
    expect(overdueSourceLabel('2026-12-16', '2026-12-16', null)).toBe('今天到期')
  })

  it('shows month-day label across weeks', () => {
    // 2026-12-13 Sunday is previous week
    expect(overdueSourceLabel('2026-12-13', '2026-12-16')).toBe('12月13日到期')
    expect(overdueSourceLabel('2026-12-09', '2026-12-16')).toBe('12月9日到期')
  })
})

describe('pendingOverdue and isDone', () => {
  it('filters only pending todos before today', () => {
    const list = pendingOverdue(
      [
        entry({ id: 'a', date: '2026-12-14' }),
        entry({ id: 'b', date: '2026-12-15', done_at: 100 }),
        entry({ id: 'c', date: '2026-12-16' }),
        entry({ id: 'd', kind: 'note', date: '2026-12-14', content: 'n' }),
      ],
      '2026-12-16',
    )
    expect(list.map((e) => e.id)).toEqual(['a'])
  })

  it('isDone reflects done_at', () => {
    expect(isDone(entry({}))).toBe(false)
    expect(isDone(entry({ done_at: 123 }))).toBe(true)
  })
})

describe('reminderLabel', () => {
  const now = new Date(2026, 11, 16, 12, 0)

  it('shows only time when reminder is on due date', () => {
    const ms = new Date(2026, 11, 16, 9, 5).getTime()
    expect(reminderLabel(ms, '2026-12-16', now)).toBe('09:05')
  })

  it('shows month-day time when on another day of same year', () => {
    const ms = new Date(2026, 11, 18, 8, 30).getTime()
    expect(reminderLabel(ms, '2026-12-16', now)).toBe('12月18日 08:30')
  })

  it('shows full date for another year', () => {
    const ms = new Date(2027, 0, 2, 7, 0).getTime()
    expect(reminderLabel(ms, '2026-12-16', now)).toBe('2027年1月2日 07:00')
  })
})
