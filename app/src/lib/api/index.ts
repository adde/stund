// Every call to the backend goes through `api`. Components never call
// Tauri's `invoke` themselves.

import { isTauri } from '@tauri-apps/api/core'
import type { DateString, Snapshot } from '../types'
import { tauriApi } from './tauri'

/** Stops listening when called. */
export type Unlisten = () => void

export interface Api {
  getSnapshot(historyFrom: DateString | null): Promise<Snapshot>
  stopTimer(): Promise<void>
  /** Another process (the CLI) wrote to the database. */
  onDataChanged(callback: () => void): Promise<Unlisten>
  /** Local midnight passed. */
  onDayChanged(callback: () => void): Promise<Unlisten>
}

/** The backend: Tauri inside the app, the mock in a plain browser. Set by `initApi`. */
export let api: Api

/** Shown in the sidebar when the app is not connected to a real backend. */
export let apiBanner: string | null = null

export async function initApi(): Promise<void> {
  if (isTauri()) {
    api = tauriApi
    return
  }
  // Development only: the mock is not part of the production bundle.
  if (import.meta.env.DEV) {
    const mock = await import('./mock')
    api = mock.createMockApi(new URLSearchParams(window.location.search).get('mock'))
    apiBanner = mock.MOCK_BANNER
    return
  }
  throw new Error('Stund runs inside its desktop window.')
}
