// The only arithmetic in the frontend: how long the running timer has run,
// and adding that to the totals the backend computed for finished entries.

import type { Day, EntryRow, Snapshot } from './types'

/** Seconds since `start`, never negative. `0` when nothing is running. */
export function elapsedSeconds(running: { start: number } | null | undefined, now: number): number {
  if (!running) return 0
  return Math.max(0, now - running.start)
}

/** A day's total: its finished entries plus the running timer if it started that day. */
export function dayTotal(day: Day, running: EntryRow | null, elapsed: number): number {
  return day.finishedSeconds + (running?.date === day.date ? elapsed : 0)
}

/** This week's total: finished entries plus the running timer if it started this week. */
export function weekTotal(
  snapshot: Pick<Snapshot, 'weekFinishedSeconds' | 'weekStart' | 'running'>,
  elapsed: number,
): number {
  const { running, weekStart, weekFinishedSeconds } = snapshot
  // Dates are `YYYY-MM-DD`, so comparing the strings compares the dates.
  return weekFinishedSeconds + (running && running.date >= weekStart ? elapsed : 0)
}
