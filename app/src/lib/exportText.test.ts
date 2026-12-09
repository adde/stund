import { describe, expect, it } from 'vitest'
import { exportedMessage, periodAfterDateChange, skippedHeading, summaryLine } from './exportText'
import type { ExportPresets } from './types'

const presets: ExportPresets = {
  thisWeek: { from: '2026-12-07', to: '2026-12-09' },
  lastWeek: { from: '2026-11-30', to: '2026-12-06' },
  thisMonth: { from: '2026-12-01', to: '2026-12-09' },
  lastMonth: { from: '2026-11-01', to: '2026-11-30' },
}

describe('summaryLine', () => {
  it('reads naturally for no, one and many rows', () => {
    expect(summaryLine(0, '0', 0)).toBe('0 rows · 0 hours to report · 0:00 tracked')
    expect(summaryLine(1, '1.5', 4800)).toBe('1 row · 1.5 hours to report · 1:20 tracked')
    expect(summaryLine(3, '6', 21_000)).toBe('3 rows · 6 hours to report · 5:50 tracked')
  })

  it('says one hour in the singular', () => {
    expect(summaryLine(1, '1', 3000)).toBe('1 row · 1 hour to report · 0:50 tracked')
  })
})

describe('skippedHeading', () => {
  it('has a singular and a plural', () => {
    expect(skippedHeading(1)).toBe('1 entry will not be exported')
    expect(skippedHeading(2)).toBe('2 entries will not be exported')
  })
})

describe('exportedMessage', () => {
  it('names rows and hours', () => {
    expect(exportedMessage(23, '41.5')).toBe('Exported 23 rows (41.5 hours)')
    expect(exportedMessage(1, '1')).toBe('Exported 1 row (1 hour)')
    expect(exportedMessage(0, '0')).toBe('Exported 0 rows (0 hours)')
  })
})

describe('periodAfterDateChange', () => {
  it('switches to custom when a date no longer matches the preset', () => {
    expect(periodAfterDateChange('thisWeek', presets, '2026-12-06', '2026-12-09')).toBe('custom')
    expect(periodAfterDateChange('lastMonth', presets, '2026-11-01', '2026-11-29')).toBe('custom')
  })

  it('keeps the preset when the dates are still its dates', () => {
    expect(periodAfterDateChange('thisWeek', presets, '2026-12-07', '2026-12-09')).toBe('thisWeek')
  })

  it('does not jump to another preset that happens to match', () => {
    expect(periodAfterDateChange('thisWeek', presets, '2026-11-30', '2026-12-06')).toBe('custom')
  })

  it('stays custom', () => {
    expect(periodAfterDateChange('custom', presets, '2026-12-07', '2026-12-09')).toBe('custom')
    expect(periodAfterDateChange('thisWeek', null, '2026-12-07', '2026-12-09')).toBe('custom')
  })
})
