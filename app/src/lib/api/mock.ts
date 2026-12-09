// A stand-in backend for developing and looking at the UI in a plain browser.
//
// It is deliberately dumb: fixture data held in memory, mutating calls make
// the obvious change, and nothing is validated. It exists to exercise layout
// and interaction, not rules. It is loaded only in development.
//
// `?mock=idle` starts without a running timer, `?mock=stale` with one that has
// run for 14 hours, and `?mock=empty` with an empty database.

import { AppError } from '../types'
import type {
  Activity,
  Catalog,
  Client,
  ClientWithProjects,
  DateString,
  Day,
  EntryForm,
  EntryMeta,
  EntryRow,
  ExportPresets,
  ExportPreview,
  Project,
  ProjectRef,
  Snapshot,
  TidigImport,
} from '../types'
import type { Api } from './index'

export const MOCK_BANNER = 'Mock data — not connected'

export interface MockEntry {
  id: number
  projectId: number | null
  activityId: number | null
  ticket: string
  description: string
  /** Unix seconds. */
  start: number
  end: number | null
}

export interface MockStore {
  clients: Client[]
  projects: Project[]
  activities: Activity[]
  entries: MockEntry[]
  defaultActivityId: number | null
  nextId: number
}

const pad = (value: number) => value.toString().padStart(2, '0')

export function nowSeconds(): number {
  return Math.floor(Date.now() / 1000)
}

export function localDate(seconds: number): DateString {
  const d = new Date(seconds * 1000)
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`
}

function localTime(seconds: number): string {
  const d = new Date(seconds * 1000)
  return `${pad(d.getHours())}:${pad(d.getMinutes())}`
}

/** Unix seconds of a local date and time of day. */
export function at(date: DateString, hours: number, minutes = 0): number {
  const [y = 1970, m = 1, d = 1] = date.split('-').map(Number)
  return Math.floor(new Date(y, m - 1, d, hours, minutes).getTime() / 1000)
}

export function addDays(date: DateString, days: number): DateString {
  const [y = 1970, m = 1, d = 1] = date.split('-').map(Number)
  const shifted = new Date(y, m - 1, d + days, 12)
  return `${shifted.getFullYear()}-${pad(shifted.getMonth() + 1)}-${pad(shifted.getDate())}`
}

function weekday(date: DateString): number {
  const [y = 1970, m = 1, d = 1] = date.split('-').map(Number)
  return new Date(y, m - 1, d, 12).getDay()
}

function mondayOf(date: DateString): DateString {
  return addDays(date, -((weekday(date) + 6) % 7))
}

// Plain lowercase ordering, like the core: no locale collation, so Å sorts last.
const byName = <T extends { name: string }>(a: T, b: T) => {
  const [x, y] = [a.name.toLowerCase(), b.name.toLowerCase()]
  return x < y ? -1 : x > y ? 1 : 0
}

function createStore(variant: string | null): MockStore {
  const store: MockStore = {
    clients: [],
    projects: [],
    activities: [
      { id: 1, name: 'Programmering', archived: false },
      { id: 2, name: 'Möte', archived: false },
    ],
    entries: [],
    defaultActivityId: 1,
    nextId: 100,
  }
  if (variant === 'empty') return store

  store.activities.push({ id: 3, name: 'Code review', archived: false })
  store.clients = [
    { id: 1, name: 'Acme AB', archived: false },
    { id: 2, name: 'Nordic Fika Co', archived: false },
    { id: 3, name: 'Åre Skidklubb', archived: false },
  ]
  store.projects = [
    { id: 1, clientId: 1, name: 'Webshop', color: '#3B82F6', archived: false },
    { id: 2, clientId: 1, name: 'Support', color: '#EF4444', archived: false },
    { id: 3, clientId: 2, name: 'Intranät', color: '#10B981', archived: false },
    { id: 4, clientId: 2, name: 'Kassasystem', color: '#F59E0B', archived: false },
    { id: 5, clientId: 3, name: 'Medlemsregister', color: '#8B5CF6', archived: false },
    { id: 6, clientId: 3, name: 'Hemsida', color: '#EC4899', archived: false },
  ]

  // Two weeks of weekdays, two entries each, plus a few special cases.
  const patterns: Array<Omit<MockEntry, 'id' | 'start' | 'end'> & { from: [number, number]; to: [number, number] }> = [
    { projectId: 1, activityId: 1, ticket: 'PROJ-123', description: 'Checkout flow: address validation', from: [8, 30], to: [11, 45] },
    { projectId: 1, activityId: 2, ticket: '', description: 'Standup, planning', from: [9, 0], to: [9, 15] },
    { projectId: 3, activityId: 1, ticket: 'INT-42', description: 'Sök i personalhandboken', from: [13, 0], to: [15, 20] },
    { projectId: 2, activityId: 1, ticket: 'SUP-7', description: 'Order export failed for customers with å, ä, ö in their name', from: [15, 30], to: [16, 10] },
    { projectId: 5, activityId: 3, ticket: '', description: 'Review: membership renewal', from: [10, 0], to: [11, 0] },
    { projectId: 4, activityId: 1, ticket: 'KASSA-311', description: 'Kvittoutskrift', from: [13, 15], to: [16, 45] },
    { projectId: 6, activityId: null, ticket: '', description: '', from: [14, 0], to: [14, 40] },
  ]
  const today = localDate(nowSeconds())
  let pattern = 0
  for (let back = 13; back >= 1; back--) {
    const date = addDays(today, -back)
    if (weekday(date) === 0 || weekday(date) === 6) continue
    for (let i = 0; i < 2; i++) {
      const p = patterns[pattern++ % patterns.length]
      if (!p) continue
      store.entries.push({
        id: store.nextId++,
        projectId: p.projectId,
        activityId: p.activityId,
        ticket: p.ticket,
        description: p.description,
        start: at(date, p.from[0], p.from[1]),
        end: at(date, p.to[0], p.to[1]),
      })
    }
  }
  // Older than the two weeks shown at first.
  for (const back of [20, 21, 45]) {
    const date = addDays(today, -back)
    store.entries.push({
      id: store.nextId++,
      projectId: 3,
      activityId: 1,
      ticket: '',
      description: 'Äldre arbete',
      start: at(date, 9, 0),
      end: at(date, 12, 0),
    })
  }
  const yesterday = addDays(today, -1)
  store.entries.push(
    // No project: shown with a warning and skipped by the export.
    { id: store.nextId++, projectId: null, activityId: 1, ticket: '', description: 'Unsorted', start: at(yesterday, 16, 30), end: at(yesterday, 17, 15) },
    // Ends on the next day.
    { id: store.nextId++, projectId: 1, activityId: 1, ticket: 'OPS-9', description: 'Night deploy', start: at(yesterday, 23, 30), end: at(today, 0, 30) },
    { id: store.nextId++, projectId: 1, activityId: 2, ticket: '', description: 'Standup', start: at(today, 8, 45), end: at(today, 9, 0) },
  )

  if (variant !== 'idle') {
    const ago = variant === 'stale' ? 14 * 3600 + 23 * 60 : 42 * 60 + 17
    store.entries.push({
      id: store.nextId++,
      projectId: 1,
      activityId: 1,
      ticket: 'PROJ-123',
      description: 'Did some work',
      start: nowSeconds() - ago,
      end: null,
    })
  }
  return store
}

export function projectRef(store: MockStore, id: number | null): ProjectRef | null {
  const project = store.projects.find((p) => p.id === id)
  const client = store.clients.find((c) => c.id === project?.clientId)
  if (!project || !client) return null
  return { id: project.id, name: project.name, color: project.color, clientId: client.id, clientName: client.name }
}

export function entryRow(store: MockStore, entry: MockEntry): EntryRow {
  const activity = store.activities.find((a) => a.id === entry.activityId)
  const date = localDate(entry.start)
  const endDate = entry.end === null ? date : localDate(entry.end)
  return {
    id: entry.id,
    ticket: entry.ticket,
    description: entry.description,
    project: projectRef(store, entry.projectId),
    activity: activity ? { id: activity.id, name: activity.name } : null,
    start: entry.start,
    end: entry.end,
    date,
    startTime: localTime(entry.start),
    endTime: entry.end === null ? null : localTime(entry.end),
    endDayOffset: Math.round((at(endDate, 12) - at(date, 12)) / 86_400),
    seconds: entry.end === null ? null : entry.end - entry.start,
  }
}

export function projectTree(store: MockStore, includeArchived: boolean): ClientWithProjects[] {
  return store.clients
    .filter((client) => includeArchived || !client.archived)
    .sort(byName)
    .flatMap((client) => {
      const all = store.projects.filter((p) => p.clientId === client.id)
      const projects = all.filter((p) => includeArchived || !p.archived).sort(byName)
      return projects.length === 0 && all.length > 0 ? [] : [{ client, projects }]
    })
}

function snapshot(store: MockStore, historyFrom: DateString | null): Snapshot {
  const today = localDate(nowSeconds())
  const weekStart = mondayOf(today)
  const from = historyFrom ?? addDays(today, -14)

  const newestFirst = [...store.entries].sort((a, b) => b.start - a.start || b.id - a.id)
  const runningEntry = newestFirst.find((entry) => entry.end === null)
  const running = runningEntry ? entryRow(store, runningEntry) : null
  const finished = newestFirst.filter((entry) => entry.end !== null).map((entry) => entryRow(store, entry))

  const days: Day[] = []
  for (const row of finished) {
    if (row.date < from) continue
    let day = days.find((candidate) => candidate.date === row.date)
    if (!day) {
      day = { date: row.date, finishedSeconds: 0, entries: [] }
      days.push(day)
    }
    day.finishedSeconds += row.seconds ?? 0
    day.entries.push(row)
  }
  if (running && running.date >= from && !days.some((day) => day.date === running.date)) {
    days.push({ date: running.date, finishedSeconds: 0, entries: [] })
  }
  days.sort((a, b) => b.date.localeCompare(a.date))

  return {
    today,
    weekStart,
    historyFrom: from,
    tree: projectTree(store, false),
    activities: store.activities.filter((a) => !a.archived).sort(byName),
    defaultActivityId: store.defaultActivityId,
    running,
    days,
    weekFinishedSeconds: finished
      .filter((row) => row.date >= weekStart && row.date <= today)
      .reduce((sum, row) => sum + (row.seconds ?? 0), 0),
    hasOlder: store.entries.some((entry) => localDate(entry.start) < from),
  }
}

function stopRunning(store: MockStore): void {
  for (const entry of store.entries) {
    if (entry.end === null) entry.end = Math.max(nowSeconds(), entry.start)
  }
}

function startTimer(store: MockStore, meta: EntryMeta): void {
  stopRunning(store)
  store.entries.push({ id: store.nextId++, ...meta, start: nowSeconds(), end: null })
}

const hm = (seconds: number) => `${Math.floor(seconds / 3600)}:${pad(Math.floor((seconds % 3600) / 60))}`

function newForm(store: MockStore): EntryForm {
  const end = Math.floor(nowSeconds() / 300) * 300
  const start = end - 3600
  const latest = [...store.entries].sort((a, b) => b.start - a.start)[0]
  const project = projectRef(store, latest?.projectId ?? null)
  return {
    id: null,
    running: false,
    meta: { projectId: project?.id ?? null, activityId: store.defaultActivityId, ticket: '', description: '' },
    project,
    activity: null,
    date: localDate(start),
    startText: localTime(start),
    endText: localTime(end),
    durationText: '1:00',
    lastEdited: 'end',
    originalStart: null,
    originalEnd: null,
  }
}

function editForm(store: MockStore, entry: MockEntry): EntryForm {
  const row = entryRow(store, entry)
  return {
    id: entry.id,
    running: entry.end === null,
    meta: { projectId: entry.projectId, activityId: entry.activityId, ticket: entry.ticket, description: entry.description },
    project: row.project,
    activity: row.activity,
    date: row.date,
    startText: row.startTime,
    endText: row.endTime ?? '',
    durationText: entry.end === null ? '' : hm(entry.end - entry.start),
    lastEdited: 'end',
    originalStart: entry.start,
    originalEnd: entry.end,
  }
}

/** Reads `HH:MM` on a date. The mock does not validate: anything else is midnight. */
function timeOn(date: DateString, text: string): number {
  const [hours = 0, minutes = 0] = text.split(':').map((part) => Number(part) || 0)
  return at(date, hours, minutes)
}

function saveForm(store: MockStore, form: EntryForm): void {
  const start = timeOn(form.date, form.startText)
  let end: number | null = null
  if (!form.running) {
    end = timeOn(form.date, form.endText)
    if (end <= start) end = timeOn(addDays(form.date, 1), form.endText)
  }
  const existing = store.entries.find((entry) => entry.id === form.id)
  if (existing) Object.assign(existing, form.meta, { start, end })
  else store.entries.push({ id: store.nextId++, ...form.meta, start, end })
}

/** The palette of the core, repeated here only because the mock has no core. */
const MOCK_COLORS = [
  '#3B82F6', '#EF4444', '#10B981', '#F59E0B', '#8B5CF6', '#EC4899',
  '#14B8A6', '#F97316', '#6366F1', '#84CC16', '#06B6D4', '#A855F7',
]

function catalog(store: MockStore, includeArchived: boolean): Catalog {
  const uses = (key: 'projectId' | 'activityId', id: number) =>
    store.entries.filter((entry) => entry[key] === id).length
  return {
    clients: store.clients
      .filter((client) => includeArchived || !client.archived)
      .sort(byName)
      .map((client) => ({
        client,
        projects: store.projects
          .filter((p) => p.clientId === client.id && (includeArchived || !p.archived))
          .sort(byName)
          .map((project) => ({ project, entryCount: uses('projectId', project.id) })),
      })),
    activities: store.activities
      .filter((activity) => includeArchived || !activity.archived)
      .sort(byName)
      .map((activity) => ({ activity, entryCount: uses('activityId', activity.id) })),
    defaultActivityId: store.defaultActivityId,
  }
}

function exportPresets(): ExportPresets {
  const today = localDate(nowSeconds())
  const monday = mondayOf(today)
  const firstOfMonth = `${today.slice(0, 8)}01`
  const lastOfLastMonth = addDays(firstOfMonth, -1)
  return {
    thisWeek: { from: monday, to: today },
    lastWeek: { from: addDays(monday, -7), to: addDays(monday, -1) },
    thisMonth: { from: firstOfMonth, to: today },
    lastMonth: { from: `${lastOfLastMonth.slice(0, 8)}01`, to: lastOfLastMonth },
  }
}

/** Mirrors the rounding of the core just enough to fill the table. */
function hoursText(seconds: number): string {
  const halfHours = Math.ceil(seconds / 1800)
  return halfHours % 2 === 0 ? String(halfHours / 2) : `${Math.floor(halfHours / 2)}.5`
}

function exportPreview(store: MockStore, from: DateString, to: DateString): ExportPreview {
  if (from > to) throw new AppError('validation', 'The start date must not be after the end date.')
  const rows = [...store.entries]
    .sort((a, b) => b.start - a.start || b.id - a.id)
    .map((entry) => entryRow(store, entry))
    .filter((row) => row.date >= from && row.date <= to)
  const exported = rows.filter((row) => row.seconds !== null && row.project !== null)
  const defaultActivity =
    store.activities.find((activity) => activity.id === store.defaultActivityId)?.name ?? 'Programmering'
  return {
    from,
    to,
    header: ['Datum', 'Artikel', 'Tid (timmar)', 'Kund', 'Projekt', 'Aktivitet', 'Ärendenummer', 'Beskrivning'],
    rows: exported.map((row) => ({
      entryId: row.id,
      fields: [
        row.date,
        'Normal',
        hoursText(row.seconds ?? 0),
        row.project?.clientName ?? '',
        row.project?.name ?? '',
        row.activity?.name ?? defaultActivity,
        row.ticket,
        row.description,
      ],
      seconds: row.seconds ?? 0,
    })),
    skipped: rows
      .filter((row) => row.seconds === null || row.project === null)
      .map((entry) => ({ entry, reason: entry.seconds === null ? 'running' : 'noProject' })),
    totalHoursText: String(exported.reduce((sum, row) => sum + Math.ceil((row.seconds ?? 0) / 1800), 0) / 2),
    totalSeconds: exported.reduce((sum, row) => sum + (row.seconds ?? 0), 0),
  }
}

type Json = Record<string, unknown>

/** The entries of one of Tidig's grouped lists: `[{ label, options: [...] }]`. */
function tidigOptions(document: Json, key: string): Json[] {
  const groups = document[key]
  if (!Array.isArray(groups)) return []
  return groups.flatMap((group: Json) => (Array.isArray(group.options) ? (group.options as Json[]) : []))
}

/**
 * A rough stand-in for the core's import, enough to look at the dialog: new
 * names are added and existing ones are left alone. Nothing is renamed.
 * `tidigClients` remembers which client a Tidig customer id became.
 */
function tidigImport(
  store: MockStore,
  tidigClients: Map<number, number>,
  text: string,
  write: boolean,
): TidigImport {
  let document: Json
  try {
    document = JSON.parse(text) as Json
  } catch {
    throw new AppError(
      'validation',
      'This is not complete JSON. Copy the whole response, from the first { to the last }.',
    )
  }
  const report: TidigImport = {
    newClients: [],
    renamedClients: [],
    unchangedClients: 0,
    newProjects: [],
    renamedProjects: [],
    unchangedProjects: 0,
    newActivities: [],
    renamedActivities: [],
    unchangedActivities: 0,
    skipped: [],
    missingClients: [],
    missingProjects: [],
  }
  const same = (a: string, b: string) => a.toLowerCase() === b.toLowerCase()
  // A preview works on copies, so that it changes nothing.
  const clients = write ? store.clients : [...store.clients]
  const projects = write ? store.projects : [...store.projects]
  const activities = write ? store.activities : [...store.activities]
  const linked = write ? tidigClients : new Map(tidigClients)

  for (const customer of tidigOptions(document, 'customers')) {
    const name = String(customer.name)
    let client = clients.find((candidate) => same(candidate.name, name))
    if (client) report.unchangedClients += 1
    else {
      client = { id: store.nextId++, name, archived: false }
      clients.push(client)
      report.newClients.push(name)
    }
    linked.set(Number(customer.customerId), client.id)
  }
  for (const project of tidigOptions(document, 'projects')) {
    const name = String(project.name)
    const clientId = linked.get(Number(project.customerId))
    const client = clients.find((candidate) => candidate.id === clientId)
    if (!client) {
      report.skipped.push({
        name,
        reason: 'Its customer is not in the app yet. Import the customers from Tidig first.',
      })
    } else if (projects.some((p) => p.clientId === client.id && same(p.name, name))) {
      report.unchangedProjects += 1
    } else {
      const color = MOCK_COLORS[projects.length % MOCK_COLORS.length] ?? '#3B82F6'
      projects.push({ id: store.nextId++, clientId: client.id, name, color, archived: false })
      report.newProjects.push({ client: client.name, name })
    }
  }
  for (const activity of tidigOptions(document, 'defaultActivities')) {
    const name = String(activity.name)
    if (activities.some((candidate) => same(candidate.name, name))) report.unchangedActivities += 1
    else {
      activities.push({ id: store.nextId++, name, archived: false })
      report.newActivities.push(name)
    }
  }
  report.newClients.sort((a, b) => a.localeCompare(b))
  report.newActivities.sort((a, b) => a.localeCompare(b))
  return report
}

function patch<T extends { id: number }>(items: T[], id: number, change: Partial<T>): void {
  const item = items.find((candidate) => candidate.id === id)
  if (item) Object.assign(item, change)
}

export function createMockApi(variant: string | null): Api {
  const store = createStore(variant)
  const tidigClients = new Map<number, number>()
  return {
    getSnapshot: async (historyFrom) => snapshot(store, historyFrom),

    startTimer: async (meta) => startTimer(store, meta),
    stopTimer: async () => stopRunning(store),
    discardTimer: async () => {
      store.entries = store.entries.filter((entry) => entry.end !== null)
    },
    updateRunningMeta: async (meta) => {
      const running = store.entries.find((entry) => entry.end === null)
      if (running) Object.assign(running, meta)
    },
    continueEntry: async (id) => {
      const source = store.entries.find((entry) => entry.id === id)
      if (!source) return
      const { projectId, activityId, ticket, description } = source
      startTimer(store, { projectId, activityId, ticket, description })
    },

    entryFormNew: async () => newForm(store),
    entryFormEdit: async (id) => {
      const entry = store.entries.find((candidate) => candidate.id === id)
      if (!entry) throw new AppError('notFound', 'That entry no longer exists.')
      return editForm(store, entry)
    },
    // No parsing here: the form comes back as it was and can always be saved.
    entryFormRecalc: async (form) => ({
      form,
      startError: null,
      endError: null,
      durationError: null,
      endsNextDay: false,
      longWarning: false,
      canSave: true,
    }),
    entryFormSave: async (form) => saveForm(store, form),
    deleteEntry: async (id) => {
      store.entries = store.entries.filter((entry) => entry.id !== id)
    },

    getCatalog: async (includeArchived) => catalog(store, includeArchived),
    projectColors: async () => MOCK_COLORS,
    createClient: async (name) => {
      store.clients.push({ id: store.nextId++, name, archived: false })
    },
    renameClient: async (id, name) => patch(store.clients, id, { name }),
    setClientArchived: async (id, archived) => patch(store.clients, id, { archived }),
    deleteClient: async (id) => {
      store.clients = store.clients.filter((client) => client.id !== id)
      store.projects = store.projects.filter((project) => project.clientId !== id)
    },
    createProject: async (clientId, name, color) => {
      const assigned = color ?? MOCK_COLORS[store.projects.length % MOCK_COLORS.length] ?? '#3B82F6'
      store.projects.push({ id: store.nextId++, clientId, name, color: assigned, archived: false })
    },
    updateProject: async (id, change) => patch(store.projects, id, change),
    setProjectArchived: async (id, archived) => patch(store.projects, id, { archived }),
    deleteProject: async (id) => {
      store.projects = store.projects.filter((project) => project.id !== id)
    },
    createActivity: async (name) => {
      store.activities.push({ id: store.nextId++, name, archived: false })
    },
    renameActivity: async (id, name) => patch(store.activities, id, { name }),
    setActivityArchived: async (id, archived) => patch(store.activities, id, { archived }),
    deleteActivity: async (id) => {
      store.activities = store.activities.filter((activity) => activity.id !== id)
      if (store.defaultActivityId === id) store.defaultActivityId = null
    },
    setDefaultActivity: async (id) => {
      store.defaultActivityId = id
    },

    tidigPreview: async (text) => tidigImport(store, tidigClients, text, false),
    tidigImport: async (text) => tidigImport(store, tidigClients, text, true),

    exportPresets: async () => exportPresets(),
    exportPreview: async (from, to) => exportPreview(store, from, to),
    exportDefaultPath: async () => '/Users/you/Downloads/time-entries.csv',
    // There is no save dialog in a browser: pretend the suggestion was accepted.
    chooseExportPath: async (defaultPath) => defaultPath,
    exportCsv: async (from, to, path) => {
      const preview = exportPreview(store, from, to)
      return { path, rowCount: preview.rows.length, totalHoursText: preview.totalHoursText }
    },
    revealFile: async () => {},

    // Nothing else writes to the mock, and the page is reloaded more often
    // than midnight passes.
    onDataChanged: async () => () => {},
    onDayChanged: async () => () => {},
  }
}
