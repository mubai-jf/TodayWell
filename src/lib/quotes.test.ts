import { describe, expect, it } from 'vitest'
import {
  DAILY_QUOTES,
  ENCOURAGE_QUOTES,
  RESTDAY_QUOTES,
  dailyQuote,
  randomEncourage,
  restDayEncourage,
} from './quotes'

describe('quotes', () => {
  it('pools are non-empty', () => {
    expect(DAILY_QUOTES.length).toBeGreaterThanOrEqual(30)
    expect(ENCOURAGE_QUOTES.length).toBeGreaterThanOrEqual(20)
  })

  it('dailyQuote is stable for same date and changes across adjacent days', () => {
    expect(dailyQuote('2026-12-16')).toBe(dailyQuote('2026-12-16'))
    expect(dailyQuote('2026-12-16')).not.toBe(dailyQuote('2026-12-17'))
    expect(DAILY_QUOTES).toContain(dailyQuote('2026-01-01'))
  })

  it('randomEncourage always returns a pool item', () => {
    expect(ENCOURAGE_QUOTES).toContain(randomEncourage(() => 0))
    expect(ENCOURAGE_QUOTES).toContain(randomEncourage(() => 0.999999))
  })

  it('restDayEncourage returns a rest-day warm message', () => {
    expect(RESTDAY_QUOTES.length).toBeGreaterThanOrEqual(8)
    expect(RESTDAY_QUOTES).toContain(restDayEncourage(() => 0))
    expect(RESTDAY_QUOTES).toContain(restDayEncourage(() => 0.999999))
  })
})
