// The timer card edits the running entry through a local buffer, so that a
// refresh from the backend cannot overwrite what the user is typing.

import type { EntryMeta, EntryRow, Snapshot } from './types'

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

/**
 * The idle draft with anything removed that can no longer be picked: a
 * project or an activity that was archived or deleted in the meantime.
 * Returns the same object when nothing had to change.
 */
export function pruneDraft(draft: EntryMeta, snapshot: Pick<Snapshot, 'tree' | 'activities'>): EntryMeta {
  const projectGone =
    draft.projectId !== null &&
    !snapshot.tree.some(({ projects }) => projects.some((project) => project.id === draft.projectId))
  const activityGone =
    draft.activityId !== null &&
    !snapshot.activities.some((activity) => activity.id === draft.activityId)
  if (!projectGone && !activityGone) return draft
  return {
    ...draft,
    projectId: projectGone ? null : draft.projectId,
    activityId: activityGone ? null : draft.activityId,
  }
}

/**
 * The idle draft after the default activity changed from `previous` to
 * `next`. A draft that still has the old default follows the change; one
 * where another activity was picked is left alone.
 */
export function followDefault(
  draft: EntryMeta,
  previous: number | null,
  next: number | null,
): EntryMeta {
  if (previous === next || draft.activityId !== previous) return draft
  return { ...draft, activityId: next }
}
