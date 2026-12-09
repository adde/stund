// Every call to the backend goes through `api`. Components never call
// Tauri's `invoke` themselves.

import { isTauri } from '@tauri-apps/api/core'
import type {
  Catalog,
  DateString,
  EntryForm,
  EntryMeta,
  ExportPresets,
  ExportPreview,
  ExportResult,
  FormCheck,
  ProjectChange,
  Snapshot,
  TidigImport,
  TimeField,
} from '../types'
import { tauriApi } from './tauri'

/** Stops listening when called. */
export type Unlisten = () => void

export interface Api {
  getSnapshot(historyFrom: DateString | null): Promise<Snapshot>

  /** Starts a timer, stopping the running one first. */
  startTimer(meta: EntryMeta): Promise<void>
  stopTimer(): Promise<void>
  discardTimer(): Promise<void>
  /** Changes the classification of the running entry. */
  updateRunningMeta(meta: EntryMeta): Promise<void>
  /** Starts a timer with the classification of an existing entry. */
  continueEntry(id: number): Promise<void>

  /** A form for a new entry, with its defaults. */
  entryFormNew(): Promise<EntryForm>
  entryFormEdit(id: number): Promise<EntryForm>
  /** Re-derives start, end and duration after `edited` was committed. */
  entryFormRecalc(form: EntryForm, edited: TimeField): Promise<FormCheck>
  /** Creates or updates the entry, depending on `form.id`. */
  entryFormSave(form: EntryForm): Promise<void>
  deleteEntry(id: number): Promise<void>

  /** Clients, projects and activities with their entry counts. */
  getCatalog(includeArchived: boolean): Promise<Catalog>
  /** The palette offered for projects. */
  projectColors(): Promise<string[]>
  createClient(name: string): Promise<void>
  renameClient(id: number, name: string): Promise<void>
  setClientArchived(id: number, archived: boolean): Promise<void>
  deleteClient(id: number): Promise<void>
  /** Without a colour the backend assigns the next one from the palette. */
  createProject(clientId: number, name: string, color: string | null): Promise<void>
  updateProject(id: number, change: ProjectChange): Promise<void>
  setProjectArchived(id: number, archived: boolean): Promise<void>
  deleteProject(id: number): Promise<void>
  createActivity(name: string): Promise<void>
  renameActivity(id: number, name: string): Promise<void>
  setActivityArchived(id: number, archived: boolean): Promise<void>
  deleteActivity(id: number): Promise<void>
  setDefaultActivity(id: number): Promise<void>

  /** What importing the JSON document pasted from Tidig would do. */
  tidigPreview(text: string): Promise<TidigImport>
  /** Imports the document and reports what was done. */
  tidigImport(text: string): Promise<TidigImport>

  exportPresets(): Promise<ExportPresets>
  /** What exporting the period would write and skip. */
  exportPreview(from: DateString, to: DateString): Promise<ExportPreview>
  /** The path suggested in the save dialog. */
  exportDefaultPath(): Promise<string>
  /** Shows the system's save dialog. Resolves to `null` when it was cancelled. */
  chooseExportPath(defaultPath: string): Promise<string | null>
  exportCsv(from: DateString, to: DateString, path: string): Promise<ExportResult>
  /** Shows the file in the system's file manager. */
  revealFile(path: string): Promise<void>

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
