import { describe, expect, it } from 'vitest'
import { dayMark, isRestDay, parseHolidayCn, registerYearData } from './holidays'

describe('dayMark', () => {
  it('marks 2026 national day as holiday with name', () => {
    expect(dayMark('2026-10-01')).toEqual({ type: 'holiday', name: '国庆节' })
    expect(dayMark('2026-10-07')).toEqual({ type: 'holiday', name: '国庆节' })
  })

  it('marks make-up workdays overriding weekend', () => {
    expect(dayMark('2026-10-10')).toEqual({ type: 'workday' })
    expect(dayMark('2026-09-20')).toEqual({ type: 'workday' })
    expect(dayMark('2026-01-04')).toEqual({ type: 'workday' })
  })

  it('marks ordinary weekend and workday', () => {
    expect(dayMark('2026-10-11')).toEqual({ type: 'weekend' })
    expect(dayMark('2026-10-08')).toEqual({ type: 'normal' })
  })

  it('falls back to weekend only for years without data', () => {
    expect(dayMark('2027-01-02')).toEqual({ type: 'weekend' })
    expect(dayMark('2027-01-04')).toEqual({ type: 'normal' })
  })

  it('treats holidays and weekends as rest days, make-up workdays not', () => {
    expect(isRestDay('2026-10-01')).toBe(true)
    expect(isRestDay('2026-10-11')).toBe(true)
    expect(isRestDay('2026-10-10')).toBe(false)
    expect(isRestDay('2026-10-08')).toBe(false)
    expect(isRestDay('2027-01-02')).toBe(true)
  })

  it('parses and registers remote holiday-cn data for another year', () => {
    const raw = {
      year: 2030,
      days: [
        { name: '元旦', date: '2030-01-01', isOffDay: true },
        { name: '元旦', date: '2030-01-02', isOffDay: true },
        { name: '元旦', date: '2030-01-05', isOffDay: false },
      ],
    }
    const parsed = parseHolidayCn(raw, 2030)
    expect(parsed).toEqual({
      year: 2030,
      holidays: { '2030-01-01': '元旦', '2030-01-02': '元旦' },
      workdays: ['2030-01-05'],
    })
    registerYearData(parsed!)
    expect(dayMark('2030-01-01')).toEqual({ type: 'holiday', name: '元旦' })
    expect(dayMark('2030-01-05')).toEqual({ type: 'workday' })
    expect(parseHolidayCn({ nope: 1 }, 2030)).toBeNull()
  })
})
