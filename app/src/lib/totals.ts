// The only arithmetic in the frontend: how long the running timer has run.

/** Seconds since `start`, never negative. `0` when nothing is running. */
export function elapsedSeconds(running: { start: number } | null | undefined, now: number): number {
  if (!running) return 0
  return Math.max(0, now - running.start)
}
