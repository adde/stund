// What the entry dialog and the delete confirmation should show. They are
// opened from several places (the toolbar, a row, the timer card, the
// export view), so their state lives here and the two components are mounted
// once, in App.svelte.

export type EntryRequest = { kind: 'new' } | { kind: 'edit'; id: number }

export interface PendingDelete {
  id: number
  /** Time range and description, shown in the confirmation. */
  summary: string
  /** Called after the entry was deleted. */
  onDeleted?: () => void
}

class EntryDialogState {
  /** The entry the dialog is open for; `null` when it is closed. */
  request = $state<EntryRequest | null>(null)
  /** The entry waiting for the user to confirm its deletion. */
  pendingDelete = $state<PendingDelete | null>(null)
}

export const entryDialog = new EntryDialogState()

export function openNewEntry(): void {
  if (!entryDialog.request) entryDialog.request = { kind: 'new' }
}

export function openEditEntry(id: number): void {
  if (!entryDialog.request) entryDialog.request = { kind: 'edit', id }
}

export function requestDelete(pending: PendingDelete): void {
  entryDialog.pendingDelete = pending
}
