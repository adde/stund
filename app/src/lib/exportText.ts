// Wording and the period rule of the Export view. Numbers arrive formatted
// from the backend; nothing here rounds, counts time or builds CSV.

import { formatHm } from './format'
import type { DateString, ExportPreset, ExportPresets } from './types'

export type Period = ExportPreset | 'custom'

export const PERIODS: ReadonlyArray<{ value: Period; label: string }> = [
  { value: 'thisWeek', label: 'This week' },
  { value: 'lastWeek', label: 'Last week' },
  { value: 'thisMonth', label: 'This month' },
  { value: 'lastMonth', label: 'Last month' },
  { value: 'custom', label: 'Custom' },
]

/**
 * The period the control shows after a date field was changed by hand: the
 * selected preset while the dates are still exactly its dates, otherwise
 * `custom`.
 */
export function periodAfterDateChange(
  selected: Period,
  presets: ExportPresets | null,
  from: DateString,
  to: DateString,
): Period {
  if (selected === 'custom' || !presets) return 'custom'
  const range = presets[selected]
  return range.from === from && range.to === to ? selected : 'custom'
}

/** `3 rows · 6 hours to report · 5:50 tracked` */
export function summaryLine(rowCount: number, totalHoursText: string, totalSeconds: number): string {
  const rows = rowCount === 1 ? '1 row' : `${rowCount} rows`
  const hours = totalHoursText === '1' ? '1 hour' : `${totalHoursText} hours`
  return `${rows} · ${hours} to report · ${formatHm(totalSeconds)} tracked`
}

/** `2 entries will not be exported` */
export function skippedHeading(count: number): string {
  return count === 1 ? '1 entry will not be exported' : `${count} entries will not be exported`
}

/** `Exported 23 rows (41.5 hours)` */
export function exportedMessage(rowCount: number, totalHoursText: string): string {
  const rows = rowCount === 1 ? '1 row' : `${rowCount} rows`
  const hours = totalHoursText === '1' ? '1 hour' : `${totalHoursText} hours`
  return `Exported ${rows} (${hours})`
}
