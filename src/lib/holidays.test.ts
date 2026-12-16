import { describe, expect, it } from 'vitest'
import { dayMark, isRestDay } from './holidays'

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
})
