import { describe, expect, it } from 'vitest'
import { shiftDate } from './dates'

describe('shiftDate', () => {
  it('moves back and forth across months and years', () => {
    expect(shiftDate('2026-12-09', -28)).toBe('2026-11-11')
    expect(shiftDate('2026-01-10', -28)).toBe('2025-12-13')
    expect(shiftDate('2026-12-31', 1)).toBe('2027-01-01')
    expect(shiftDate('2028-03-01', -1)).toBe('2028-02-29')
    expect(shiftDate('2026-12-09', 0)).toBe('2026-12-09')
  })

  it('passes through something that is not a date', () => {
    expect(shiftDate('soon', 1)).toBe('soon')
  })
})
