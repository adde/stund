<script lang="ts">
  import Square from '@lucide/svelte/icons/square'
  import { api } from '../api'
  import { formatHms } from '../format'
  import { act, app } from '../state/app.svelte'
  import IconButton from './IconButton.svelte'

  // Visible in every view while a timer runs.
  const running = $derived(app.snapshot?.running ?? null)
  const caption = $derived(running ? running.project?.name || running.description : '')
</script>

{#if running}
  <div class="relative mx-2 mb-2 rounded-row transition-colors duration-[120ms] hover:bg-hover">
    <button
      type="button"
      class="flex w-full flex-col gap-0.5 rounded-row py-2 pr-10 pl-2.5 text-left"
      title="Show the timer"
      onclick={() => (app.view = 'timer')}
    >
      <span class="flex items-center gap-2">
        <span
          class="size-2 shrink-0 animate-pulse-dot rounded-full bg-running"
          aria-hidden="true"
        ></span>
        <span class="font-medium tabular-nums">
          <span class="sr-only">Timer running, </span>{formatHms(app.runningElapsed)}
        </span>
      </span>
      {#if caption}
        <span class="truncate pl-4 text-small text-fg-muted" title={caption}>{caption}</span>
      {/if}
    </button>
    <IconButton
      icon={Square}
      label="Stop timer"
      class="absolute top-1.5 right-1.5 [&_svg]:fill-current"
      onclick={() => act(() => api.stopTimer())}
    />
  </div>
{/if}
