// The real backend: one thin, typed function per Tauri command.
// This is the only file that calls `invoke`.

import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { save } from '@tauri-apps/plugin-dialog'
import { revealItemInDir } from '@tauri-apps/plugin-opener'
import {
  AppError,
  type Catalog,
  type DateString,
  type EntryForm,
  type EntryMeta,
  type ErrorKind,
  type ExportPresets,
  type ExportPreview,
  type ExportResult,
  type FormCheck,
  type ProjectChange,
  type Snapshot,
  type TidigImport,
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

  getCatalog: (includeArchived: boolean) => call<Catalog>('get_catalog', { includeArchived }),
  projectColors: () => call<string[]>('project_colors'),
  createClient: (name: string) => call<void>('create_client', { name }),
  renameClient: (id: number, name: string) => call<void>('rename_client', { id, name }),
  setClientArchived: (id: number, archived: boolean) =>
    call<void>('set_client_archived', { id, archived }),
  deleteClient: (id: number) => call<void>('delete_client', { id }),
  createProject: (clientId: number, name: string, color: string | null) =>
    call<void>('create_project', { clientId, name, color }),
  updateProject: (id: number, change: ProjectChange) =>
    call<void>('update_project', { id, change }),
  setProjectArchived: (id: number, archived: boolean) =>
    call<void>('set_project_archived', { id, archived }),
  deleteProject: (id: number) => call<void>('delete_project', { id }),
  createActivity: (name: string) => call<void>('create_activity', { name }),
  renameActivity: (id: number, name: string) => call<void>('rename_activity', { id, name }),
  setActivityArchived: (id: number, archived: boolean) =>
    call<void>('set_activity_archived', { id, archived }),
  deleteActivity: (id: number) => call<void>('delete_activity', { id }),
  setDefaultActivity: (id: number) => call<void>('set_default_activity', { id }),

  tidigPreview: (text: string) => call<TidigImport>('tidig_preview', { text }),
  tidigImport: (text: string) => call<TidigImport>('tidig_import', { text }),

  exportPresets: () => call<ExportPresets>('export_presets'),
  exportPreview: (from: DateString, to: DateString) =>
    call<ExportPreview>('export_preview', { from, to }),
  exportDefaultPath: () => call<string>('export_default_path'),
  chooseExportPath: (defaultPath: string) =>
    save({ defaultPath, filters: [{ name: 'CSV', extensions: ['csv'] }] }),
  exportCsv: (from: DateString, to: DateString, path: string) =>
    call<ExportResult>('export_csv', { from, to, path }),
  revealFile: (path: string) => revealItemInDir(path),

  onDataChanged: (callback) => on('data-changed', callback),
  onDayChanged: (callback) => on('day-changed', callback),
}
