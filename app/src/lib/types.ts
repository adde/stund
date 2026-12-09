// TypeScript mirror of the shapes the backend sends (app/src-tauri/src/dto.rs
// and the model structs of stund-core). Hand-written; when a shape changes in
// Rust it changes here in the same commit, and a Rust test pins its JSON keys.

/** A local calendar date as `YYYY-MM-DD`. */
export type DateString = string

export type ErrorKind = 'validation' | 'conflict' | 'inUse' | 'notFound' | 'internal'

/** An error from a backend command. */
export class AppError extends Error {
  readonly kind: ErrorKind

  constructor(kind: ErrorKind, message: string) {
    super(message)
    this.name = 'AppError'
    this.kind = kind
  }
}

export interface Client {
  id: number
  name: string
  archived: boolean
}

export interface Project {
  id: number
  clientId: number
  name: string
  /** `#RRGGBB` */
  color: string
  archived: boolean
}

export interface Activity {
  id: number
  name: string
  archived: boolean
}

export interface ClientWithProjects {
  client: Client
  projects: Project[]
}

export interface ProjectRef {
  id: number
  name: string
  color: string
  clientId: number
  clientName: string
}

export interface ActivityRef {
  id: number
  name: string
}

/** One entry, ready to display. */
export interface EntryRow {
  id: number
  ticket: string
  description: string
  project: ProjectRef | null
  activity: ActivityRef | null
  /** Unix seconds. */
  start: number
  end: number | null
  /** Local date of the start. */
  date: DateString
  /** Local time of day, `09:00`. */
  startTime: string
  endTime: string | null
  /** 0, or 1 when the end is on the next local date. */
  endDayOffset: number
  /** `null` while running. */
  seconds: number | null
}

export interface Day {
  date: DateString
  finishedSeconds: number
  /** Finished entries only, newest first. */
  entries: EntryRow[]
}

export interface Snapshot {
  today: DateString
  weekStart: DateString
  historyFrom: DateString
  tree: ClientWithProjects[]
  activities: Activity[]
  defaultActivityId: number | null
  running: EntryRow | null
  /** Newest first. The running entry is not in any day. */
  days: Day[]
  weekFinishedSeconds: number
  /** Whether entries exist that started before `historyFrom`. */
  hasOlder: boolean
}

/** The user-editable classification of an entry. */
export interface EntryMeta {
  projectId: number | null
  activityId: number | null
  ticket: string
  description: string
}

/** Which of the three time fields of the entry form was just committed. */
export type TimeField = 'start' | 'end' | 'duration'

/** The add/edit entry form. The texts hold what is in the inputs. */
export interface EntryForm {
  /** `null` for a new entry. */
  id: number | null
  running: boolean
  meta: EntryMeta
  /** Labels a selected project that is archived. */
  project: ProjectRef | null
  /** Labels a selected activity that is archived. */
  activity: ActivityRef | null
  date: DateString
  startText: string
  /** Empty while running. */
  endText: string
  /** Empty while running. */
  durationText: string
  lastEdited: 'end' | 'duration'
  /** Unix seconds of the stored start, for an entry being edited. */
  originalStart: number | null
  originalEnd: number | null
}

/** A form after the backend re-derived its linked fields. */
export interface FormCheck {
  form: EntryForm
  startError: string | null
  endError: string | null
  durationError: string | null
  endsNextDay: boolean
  /** The duration is above 16 hours. */
  longWarning: boolean
  canSave: boolean
}

/** Everything the Projects and Activities views list. */
export interface Catalog {
  clients: CatalogClient[]
  activities: CatalogActivity[]
  defaultActivityId: number | null
}

export interface CatalogClient {
  client: Client
  projects: CatalogProject[]
}

export interface CatalogProject {
  project: Project
  entryCount: number
}

export interface CatalogActivity {
  activity: Activity
  entryCount: number
}

/** Fields of a project to change; a missing field is left as it is. */
export interface ProjectChange {
  clientId?: number
  name?: string
  color?: string
}

export interface DateRange {
  from: DateString
  to: DateString
}

/** The periods offered by the export view, computed for today. */
export interface ExportPresets {
  thisWeek: DateRange
  lastWeek: DateRange
  thisMonth: DateRange
  lastMonth: DateRange
}

export type ExportPreset = keyof ExportPresets

export type SkipReason = 'noProject' | 'running'

/** What an export of a period would write, and what it would leave out. */
export interface ExportPreview {
  from: DateString
  to: DateString
  /** The CSV header. */
  header: string[]
  rows: PreviewRow[]
  skipped: SkippedRow[]
  /** Hours to report, as the export writes them: `41.5`. */
  totalHoursText: string
  totalSeconds: number
}

export interface PreviewRow {
  entryId: number
  /** Exactly the eight fields that are written to the file. */
  fields: string[]
  /** Actual tracked time. */
  seconds: number
}

export interface SkippedRow {
  entry: EntryRow
  reason: SkipReason
}

export interface ExportResult {
  path: string
  rowCount: number
  totalHoursText: string
}

export type ViewId = 'timer' | 'projects' | 'activities' | 'export'

/** A name that changes in an import: `from` is the app's, `to` is Tidig's. */
export interface Rename {
  from: string
  to: string
}

/** A project together with the name of its client. */
export interface ProjectName {
  client: string
  name: string
}

/** Something an import leaves out, and why. */
export interface SkippedName {
  name: string
  reason: string
}

/** What importing a document from Tidig does, or would do. */
export interface TidigImport {
  newClients: string[]
  renamedClients: Rename[]
  unchangedClients: number
  newProjects: ProjectName[]
  renamedProjects: Rename[]
  unchangedProjects: number
  newActivities: string[]
  renamedActivities: Rename[]
  unchangedActivities: number
  skipped: SkippedName[]
  /** Came from Tidig earlier and are not in the document. Only reported. */
  missingClients: string[]
  missingProjects: ProjectName[]
}
