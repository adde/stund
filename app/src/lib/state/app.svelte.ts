// The app's state: the latest snapshot from the backend, the current view,
// the ticking clock and the toasts.

import { api } from '../api'
import { elapsedSeconds } from '../totals'
import { AppError, type DateString, type Snapshot, type ViewId } from '../types'

export interface ToastAction {
  label: string
  run: () => void
}

export interface Toast {
  id: number
  kind: 'info' | 'error'
  message: string
  action?: ToastAction
}

const INFO_MS = 4000
const ERROR_MS = 8000

class AppState {
  /** `null` until the first snapshot has arrived. */
  snapshot = $state<Snapshot | null>(null)
  view = $state<ViewId>('timer')
  /** Unix seconds; ticks once a second. */
  now = $state(Math.floor(Date.now() / 1000))
  /** First date of the entry list; `null` means the backend's default. */
  historyFrom = $state<DateString | null>(null)
  toasts = $state<Toast[]>([])

  /** Seconds the running timer has run; `0` when idle. */
  get runningElapsed(): number {
    return elapsedSeconds(this.snapshot?.running, this.now)
  }
}

export const app = new AppState()

let nextToastId = 1

export function dismissToast(id: number): void {
  app.toasts = app.toasts.filter((toast) => toast.id !== id)
}

export function toast(message: string, kind: 'info' | 'error' = 'info', action?: ToastAction): void {
  const id = nextToastId++
  app.toasts = [...app.toasts, { id, kind, message, action }]
  setTimeout(() => dismissToast(id), kind === 'error' ? ERROR_MS : INFO_MS)
}

export function errorMessage(error: unknown): string {
  return error instanceof Error ? error.message : String(error)
}

/** Errors the caller can show next to the input that caused them. */
export function isInlineError(error: unknown): error is AppError {
  return (
    error instanceof AppError &&
    (error.kind === 'validation' || error.kind === 'conflict' || error.kind === 'inUse')
  )
}

/** Fetches a fresh snapshot. On failure the previous one is kept and a toast is shown. */
export async function refresh(): Promise<void> {
  try {
    app.snapshot = await api.getSnapshot(app.historyFrom)
  } catch (error) {
    toast(errorMessage(error), 'error')
  }
}

/**
 * Runs a mutating call, then refreshes. `validation`, `conflict` and `inUse`
 * errors are re-thrown untouched so the caller can show them inline. Any other
 * error is shown as a toast before it is re-thrown, and the snapshot is
 * refreshed because it is probably stale.
 */
export async function mutate<T>(call: () => Promise<T>): Promise<T> {
  let result: T
  try {
    result = await call()
  } catch (error) {
    if (!isInlineError(error)) {
      toast(errorMessage(error), 'error')
      await refresh()
    }
    throw error
  }
  await refresh()
  return result
}

/**
 * `mutate` for callers with no inline place for errors: every error ends up
 * as a toast. Resolves to whether the call succeeded.
 */
export async function act(call: () => Promise<unknown>): Promise<boolean> {
  try {
    await mutate(call)
    return true
  } catch (error) {
    if (isInlineError(error)) toast(error.message, 'error')
    return false
  }
}

function startClock(): () => void {
  let timer: ReturnType<typeof setTimeout>
  const tick = () => {
    const ms = Date.now()
    app.now = Math.floor(ms / 1000)
    // Aim just past the next full second so the display does not stutter.
    timer = setTimeout(tick, 1000 - (ms % 1000) + 5)
  }
  // Timers are throttled while the window is hidden; catch up when it returns.
  const onVisible = () => {
    if (document.visibilityState === 'visible') app.now = Math.floor(Date.now() / 1000)
  }
  tick()
  document.addEventListener('visibilitychange', onVisible)
  return () => {
    clearTimeout(timer)
    document.removeEventListener('visibilitychange', onVisible)
  }
}

/** Loads the first snapshot, starts the clock and follows backend events. Returns a stop function. */
export function start(): () => void {
  const stopClock = startClock()
  let stopped = false
  const unlisten: Array<() => void> = []

  void (async () => {
    await refresh()
    for (const subscribe of [api.onDataChanged, api.onDayChanged]) {
      const off = await subscribe(() => void refresh())
      if (stopped) off()
      else unlisten.push(off)
    }
  })()

  return () => {
    stopped = true
    stopClock()
    for (const off of unlisten) off()
  }
}
