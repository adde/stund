// Plain calendar arithmetic on `YYYY-MM-DD` strings. No time zones are
// involved: which date "today" is comes from the backend.

import type { DateString } from './types'

/** The date `days` later (or earlier, when negative). */
export function shiftDate(date: DateString, days: number): DateString {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(date)
  if (!match) return date
  const shifted = new Date(Date.UTC(Number(match[1]), Number(match[2]) - 1, Number(match[3]) + days))
  return shifted.toISOString().slice(0, 10)
}
