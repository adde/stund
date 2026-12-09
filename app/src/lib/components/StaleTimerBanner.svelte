<script lang="ts">
  import { api } from '../api'
  import { formatHm } from '../format'
  import { act, app } from '../state/app.svelte'
  import { openEditEntry } from '../state/entryDialog.svelte'
  import { timer } from '../state/timer.svelte'
  import Button from './Button.svelte'

  /** A timer that has run this long was probably forgotten. */
  const STALE_SECONDS = 10 * 3600

  const running = $derived(app.snapshot?.running ?? null)
  const visible = $derived(
    running !== null &&
      app.runningElapsed > STALE_SECONDS &&
      timer.dismissedStaleId !== running.id,
  )
</script>

{#if running && visible}
  <div
    role="status"
    class="mt-3 flex min-h-10 items-center gap-2 rounded-card bg-subtle py-1.5 pr-2 pl-3.5"
  >
    <p class="flex-1 text-fg-muted">
      This timer has been running for
      <span class="tabular-nums">{formatHm(app.runningElapsed)}</span>.
    </p>
    <Button size="compact" onclick={() => act(() => api.stopTimer())}>Stop now</Button>
    <Button size="compact" onclick={() => openEditEntry(running.id)}>Edit…</Button>
    <Button variant="ghost" size="compact" onclick={() => (timer.dismissedStaleId = running.id)}>
      Dismiss
    </Button>
  </div>
{/if}
