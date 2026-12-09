import { describe, expect, it } from 'vitest'
import { elapsedSeconds } from './totals'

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
