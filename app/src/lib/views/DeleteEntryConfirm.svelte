<script lang="ts">
  import { api } from '../api'
  import ConfirmDialog from '../components/ConfirmDialog.svelte'
  import { act, toast } from '../state/app.svelte'
  import { entryDialog, type PendingDelete } from '../state/entryDialog.svelte'

  // Keeps the request while the dialog closes, so the text does not vanish
  // mid-animation and the confirm handler still knows what to delete.
  let current = $state<PendingDelete | null>(null)
  $effect(() => {
    if (entryDialog.pendingDelete) current = entryDialog.pendingDelete
  })

  async function confirm() {
    const pending = current
    if (!pending) return
    // There is no undo. Deleting the running entry discards the timer.
    if (await act(() => api.deleteEntry(pending.id))) {
      toast('Entry deleted')
      pending.onDeleted?.()
    }
  }
</script>

<ConfirmDialog
  bind:open={
    () => entryDialog.pendingDelete !== null,
    (open) => {
      if (!open) entryDialog.pendingDelete = null
    }
  }
  title="Delete this entry?"
  message={current?.summary}
  confirmLabel="Delete"
  danger
  onconfirm={confirm}
/>
