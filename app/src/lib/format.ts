// Formatting for display. Together with `totals.ts` this is the only "logic"
// in the frontend; every rule about time lives in the Rust core.

import type { DateString, EntryRow } from './types'

function pad(value: number): string {
  return value.toString().padStart(2, '0')
}

/** `3909` → `1:05:09`. Must agree with `format_hms` in stund-core. */
export function formatHms(seconds: number): string {
  const s = Math.max(0, Math.floor(seconds))
  return `${Math.floor(s / 3600)}:${pad(Math.floor((s % 3600) / 60))}:${pad(s % 60)}`
}

/** `3909` → `1:05`; seconds are truncated. Must agree with `format_hm` in stund-core. */
export function formatHm(seconds: number): string {
  const s = Math.max(0, Math.floor(seconds))
  return `${Math.floor(s / 3600)}:${pad(Math.floor((s % 3600) / 60))}`
}

const WEEKDAYS = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'] as const
const MONTHS = [
  'Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec',
] as const

interface CalendarDate {
  year: number
  month: number
  day: number
  /** Days since 1970-01-01; only differences are meaningful. */
  ordinal: number
  weekday: number
}

/** Reads a `YYYY-MM-DD` string as a plain calendar date, with no time zone involved. */
function parseDate(date: DateString): CalendarDate | null {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(date)
  if (!match) return null
  const year = Number(match[1])
  const month = Number(match[2])
  const day = Number(match[3])
  const utc = new Date(Date.UTC(year, month - 1, day))
  return { year, month, day, ordinal: Math.round(utc.getTime() / 86_400_000), weekday: utc.getUTCDay() }
}

/** `Mon 7 Dec`, with the year when it differs from `today`'s. */
export function shortDate(date: DateString, today: DateString): string {
  const d = parseDate(date)
  if (!d) return date
  const label = `${WEEKDAYS[d.weekday]} ${d.day} ${MONTHS[d.month - 1]}`
  return d.year === parseDate(today)?.year ? label : `${label} ${d.year}`
}

/** `Today`, `Yesterday`, `Mon 7 Dec`, or `Mon 7 Dec 2025` when the year differs. */
export function dayLabel(date: DateString, today: DateString): string {
  const d = parseDate(date)
  const t = parseDate(today)
  if (d && t) {
    if (d.ordinal === t.ordinal) return 'Today'
    if (d.ordinal === t.ordinal - 1) return 'Yesterday'
  }
  return shortDate(date, today)
}

/** `09:00–10:20`, `23:30–00:30 +1`, or `09:00–…` while running. */
export function timeRange(row: Pick<EntryRow, 'startTime' | 'endTime' | 'endDayOffset'>): string {
  if (row.endTime === null) return `${row.startTime}–…`
  const range = `${row.startTime}–${row.endTime}`
  return row.endDayOffset > 0 ? `${range} +${row.endDayOffset}` : range
}

/** `0 entries`, `1 entry`, `12 entries`. */
export function entryCount(count: number): string {
  return count === 1 ? '1 entry' : `${count} entries`
}
