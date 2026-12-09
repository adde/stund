import { describe, expect, it } from 'vitest'
import { dayLabel, entryCount, formatHm, formatHms, shortDate, timeRange } from './format'

describe('formatHms', () => {
  // The same examples as `format_hms` in stund-core.
  it.each([
    [3909, '1:05:09'],
    [7, '0:00:07'],
    [43_200, '12:00:00'],
    [360_000, '100:00:00'],
    [0, '0:00:00'],
    [-5, '0:00:00'],
  ])('%d → %s', (seconds, text) => {
    expect(formatHms(seconds)).toBe(text)
  })
})

describe('formatHm', () => {
  // The same examples as `format_hm` in stund-core.
  it.each([
    [3909, '1:05'],
    [0, '0:00'],
    [59, '0:00'],
    [60, '0:01'],
    [360_000, '100:00'],
    [-5, '0:00'],
  ])('%d → %s', (seconds, text) => {
    expect(formatHm(seconds)).toBe(text)
  })
})

describe('dayLabel', () => {
  const today = '2026-12-09'

  it('names today and yesterday', () => {
    expect(dayLabel('2026-12-09', today)).toBe('Today')
    expect(dayLabel('2026-12-08', today)).toBe('Yesterday')
  })

  it('shows weekday, day and month for an earlier day this year', () => {
    expect(dayLabel('2026-12-07', today)).toBe('Mon 7 Dec')
    expect(dayLabel('2026-03-01', today)).toBe('Sun 1 Mar')
  })

  it('adds the year when it differs', () => {
    expect(dayLabel('2025-12-08', today)).toBe('Mon 8 Dec 2025')
  })

  it('finds yesterday across a month and a year boundary', () => {
    expect(dayLabel('2026-11-30', '2026-12-01')).toBe('Yesterday')
    expect(dayLabel('2026-12-31', '2027-01-01')).toBe('Yesterday')
  })

  it('does not call tomorrow anything special', () => {
    expect(dayLabel('2026-12-10', today)).toBe('Thu 10 Dec')
  })

  it('passes through something that is not a date', () => {
    expect(dayLabel('soon', today)).toBe('soon')
  })
})

describe('shortDate', () => {
  it('never says Today', () => {
    expect(shortDate('2026-12-09', '2026-12-09')).toBe('Wed 9 Dec')
  })
})

describe('timeRange', () => {
  it('shows start and end on the same day', () => {
    expect(timeRange({ startTime: '09:00', endTime: '10:20', endDayOffset: 0 })).toBe('09:00–10:20')
  })

  it('marks an end on the next day', () => {
    expect(timeRange({ startTime: '23:30', endTime: '00:30', endDayOffset: 1 })).toBe('23:30–00:30 +1')
  })

  it('shows an ellipsis while running', () => {
    expect(timeRange({ startTime: '09:00', endTime: null, endDayOffset: 0 })).toBe('09:00–…')
  })
})

describe('entryCount', () => {
  it('uses the singular for one', () => {
    expect(entryCount(0)).toBe('0 entries')
    expect(entryCount(1)).toBe('1 entry')
    expect(entryCount(12)).toBe('12 entries')
  })
})
