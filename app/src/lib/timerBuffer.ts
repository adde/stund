// The timer card edits the running entry through a local buffer, so that a
// refresh from the backend cannot overwrite what the user is typing.

import type { EntryMeta, EntryRow } from './types'

export const EMPTY_META: EntryMeta = { projectId: null, activityId: null, ticket: '', description: '' }

/** The classification of an entry as the backend reported it. */
export function metaOf(row: EntryRow): EntryMeta {
  return {
    projectId: row.project?.id ?? null,
    activityId: row.activity?.id ?? null,
    ticket: row.ticket,
    description: row.description,
  }
}

export function sameMeta(a: EntryMeta, b: EntryMeta): boolean {
  return (
    a.projectId === b.projectId &&
    a.activityId === b.activityId &&
    a.ticket === b.ticket &&
    a.description === b.description
  )
}

/**
 * What the edit buffer should hold after a new snapshot arrived.
 *
 * The snapshot wins, unless one of the two text inputs has the focus: then
 * the buffer is kept, so a refresh caused by another process does not disturb
 * typing. When the running entry is a different one than before, the snapshot
 * always wins.
 */
export function syncBuffer(
  buffer: EntryMeta,
  running: EntryRow | null,
  focused: boolean,
  previousId: number | null,
): EntryMeta {
  if (!running) return buffer
  if (running.id !== previousId) return metaOf(running)
  return focused ? buffer : metaOf(running)
}
