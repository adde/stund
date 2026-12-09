import { describe, expect, it } from 'vitest'
import { dayTotal, elapsedSeconds, weekTotal } from './totals'
import type { Day, EntryRow } from './types'

describe('elapsedSeconds', () => {
  it('is the time since the start', () => {
    expect(elapsedSeconds({ start: 1000 }, 3537)).toBe(2537)
  })

  it('never goes negative when the clock is slightly behind the start', () => {
    expect(elapsedSeconds({ start: 1000 }, 999)).toBe(0)
    expect(elapsedSeconds({ start: 1000 }, 1000)).toBe(0)
  })

  it('is zero when nothing is running', () => {
    expect(elapsedSeconds(null, 5000)).toBe(0)
    expect(elapsedSeconds(undefined, 5000)).toBe(0)
  })
})

function runningOn(date: string): EntryRow {
  return {
    id: 1,
    ticket: '',
    description: '',
    project: null,
    activity: null,
    start: 0,
    end: null,
    date,
    startTime: '09:00',
    endTime: null,
    endDayOffset: 0,
    seconds: null,
  }
}

describe('dayTotal', () => {
  const day: Day = { date: '2026-12-09', finishedSeconds: 3600, entries: [] }

  it('is the finished time when nothing is running', () => {
    expect(dayTotal(day, null, 0)).toBe(3600)
  })

  it('adds the running timer on the day it started', () => {
    expect(dayTotal(day, runningOn('2026-12-09'), 600)).toBe(4200)
  })

  it('ignores a timer that started on another day', () => {
    expect(dayTotal(day, runningOn('2026-12-08'), 600)).toBe(3600)
  })
})

describe('weekTotal', () => {
  const week = { weekStart: '2026-12-07', weekFinishedSeconds: 7200 }

  it('is the finished time when nothing is running', () => {
    expect(weekTotal({ ...week, running: null }, 0)).toBe(7200)
  })

  it('adds a timer that started this week, also on Monday', () => {
    expect(weekTotal({ ...week, running: runningOn('2026-12-09') }, 600)).toBe(7800)
    expect(weekTotal({ ...week, running: runningOn('2026-12-07') }, 600)).toBe(7800)
  })

  it('ignores a timer that started before this week', () => {
    expect(weekTotal({ ...week, running: runningOn('2026-12-06') }, 600)).toBe(7200)
  })
})
