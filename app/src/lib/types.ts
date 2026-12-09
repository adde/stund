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

export type ViewId = 'timer' | 'projects' | 'activities' | 'export'
