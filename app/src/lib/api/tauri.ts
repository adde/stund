// The real backend: one thin, typed function per Tauri command.
// This is the only file that calls `invoke`.

import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import {
  AppError,
  type DateString,
  type EntryForm,
  type EntryMeta,
  type ErrorKind,
  type FormCheck,
  type Snapshot,
  type TimeField,
} from '../types'
import type { Api, Unlisten } from './index'

const KINDS: readonly ErrorKind[] = ['validation', 'conflict', 'inUse', 'notFound', 'internal']

function isErrorKind(value: unknown): value is ErrorKind {
  return typeof value === 'string' && (KINDS as readonly string[]).includes(value)
}

/** Turns whatever a rejected command carries into an `AppError`. */
export function toAppError(reason: unknown): AppError {
  if (reason instanceof AppError) return reason
  if (typeof reason === 'object' && reason !== null && 'kind' in reason && 'message' in reason) {
    const { kind, message } = reason
    if (isErrorKind(kind) && typeof message === 'string') return new AppError(kind, message)
  }
  const detail = reason instanceof Error ? reason.message : String(reason)
  return new AppError('internal', `Something went wrong: ${detail}`)
}

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args)
  } catch (reason) {
    throw toAppError(reason)
  }
}

function on(event: string, callback: () => void): Promise<Unlisten> {
  return listen(event, () => callback())
}

export const tauriApi: Api = {
  getSnapshot: (historyFrom: DateString | null) => call<Snapshot>('get_snapshot', { historyFrom }),
  startTimer: (meta: EntryMeta) => call<void>('start_timer', { meta }),
  stopTimer: () => call<void>('stop_timer'),
  discardTimer: () => call<void>('discard_timer'),
  updateRunningMeta: (meta: EntryMeta) => call<void>('update_running_meta', { meta }),
  continueEntry: (id: number) => call<void>('continue_entry', { id }),
  entryFormNew: () => call<EntryForm>('entry_form_new'),
  entryFormEdit: (id: number) => call<EntryForm>('entry_form_edit', { id }),
  entryFormRecalc: (form: EntryForm, edited: TimeField) =>
    call<FormCheck>('entry_form_recalc', { form, edited }),
  entryFormSave: (form: EntryForm) => call<void>('entry_form_save', { form }),
  deleteEntry: (id: number) => call<void>('delete_entry', { id }),
  onDataChanged: (callback) => on('data-changed', callback),
  onDayChanged: (callback) => on('day-changed', callback),
}
