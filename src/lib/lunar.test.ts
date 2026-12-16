import { describe, expect, it } from 'vitest'
import { lunarLabel } from './lunar'

describe('lunarLabel', () => {
  it('shows solar term on jieqi days', () => {
    expect(lunarLabel('2026-12-07')).toEqual({ text: '大雪', highlight: true })
    expect(lunarLabel('2026-12-22')).toEqual({ text: '冬至', highlight: true })
  })

  it('shows traditional festivals and new year', () => {
    expect(lunarLabel('2026-02-16')).toEqual({ text: '除夕', highlight: true })
    expect(lunarLabel('2026-02-17')).toEqual({ text: '春节', highlight: true })
    expect(lunarLabel('2026-06-19')).toEqual({ text: '端午节', highlight: true })
    expect(lunarLabel('2026-09-25')).toEqual({ text: '中秋节', highlight: true })
    expect(lunarLabel('2027-01-01')).toEqual({ text: '元旦', highlight: true })
  })

  it('falls back to lunar day or month first day', () => {
    expect(lunarLabel('2026-12-08')).toEqual({ text: '三十', highlight: false })
    expect(lunarLabel('2026-12-09')).toEqual({ text: '冬月', highlight: false })
  })
})
