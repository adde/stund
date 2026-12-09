<script lang="ts">
  import Clock from '@lucide/svelte/icons/clock'
  import Pencil from '@lucide/svelte/icons/pencil'
  import Play from '@lucide/svelte/icons/play'
  import Trash from '@lucide/svelte/icons/trash'
  import { api } from '../api'
  import { shiftDate } from '../dates'
  import { dayLabel, formatHm, timeRange } from '../format'
  import { act, app, refresh } from '../state/app.svelte'
  import { openEditEntry, requestDelete } from '../state/entryDialog.svelte'
  import { dayTotal, weekTotal } from '../totals'
  import type { EntryRow } from '../types'
  import Button from './Button.svelte'
  import ColorDot from './ColorDot.svelte'
  import EmptyState from './EmptyState.svelte'
  import IconButton from './IconButton.svelte'
  import Pill from './Pill.svelte'

  /** How far back "Load older entries" reaches each time. */
  const OLDER_DAYS = 28

  const snapshot = $derived(app.snapshot)
  let loading = $state(false)

  function askDelete(row: EntryRow) {
    requestDelete({
      id: row.id,
      summary: `${timeRange(row)} · ${row.description || 'No description'}`,
    })
  }

  async function loadOlder() {
    if (!snapshot || loading) return
    loading = true
    app.historyFrom = shiftDate(snapshot.historyFrom, -OLDER_DAYS)
    await refresh()
    loading = false
  }

  // One grid for every row, so the columns line up across all days:
  // description | ticket | project | activity | time range | duration | actions.
  // In a narrow window the Activity column goes first, then Ticket.
  const columns = [
    'grid-cols-[minmax(0,1fr)_80px_168px_104px_100px_44px_72px]',
    '@max-[759px]:grid-cols-[minmax(0,1fr)_80px_168px_100px_44px_72px]',
    '@max-[639px]:grid-cols-[minmax(0,1fr)_168px_100px_44px_72px]',
  ]
</script>

{#if snapshot}
  <div class="@container">
    {#if snapshot.days.length === 0}
      {#if snapshot.hasOlder}
        <EmptyState
          icon={Clock}
          title="Nothing since {dayLabel(snapshot.historyFrom, snapshot.today)}"
          detail="Start the timer or add an entry."
        />
      {:else}
        <EmptyState
          icon={Clock}
          title="No time tracked yet"
          detail="Start the timer or add an entry."
        />
      {/if}
    {:else}
      <div class="flex items-baseline justify-between px-2 pt-2 text-fg-muted">
        <span>This week</span>
        <span class="tabular-nums">{formatHm(weekTotal(snapshot, app.runningElapsed))}</span>
      </div>

      {#each snapshot.days as day (day.date)}
        <section class="mt-5" aria-labelledby="day-{day.date}">
          <div class="flex items-baseline justify-between px-2 pb-1">
            <h2 id="day-{day.date}" class="font-semibold">{dayLabel(day.date, snapshot.today)}</h2>
            <span class="font-medium tabular-nums">
              {formatHm(dayTotal(day, snapshot.running, app.runningElapsed))}
            </span>
          </div>
          <ul>
            {#each day.entries as row (row.id)}
              <!-- Double-click edits; the Edit button does the same for the keyboard. -->
              <li
                ondblclick={() => openEditEntry(row.id)}
                class={[
                  'group grid h-9 items-center gap-2.5 rounded-row px-2',
                  'transition-colors duration-[120ms] ease-out hover:bg-hover focus-within:bg-hover',
                  columns,
                ]}
              >
                {#if row.description}
                  <span class="truncate" title={row.description}>{row.description}</span>
                {:else}
                  <span class="truncate text-fg-faint">No description</span>
                {/if}

                <span class="truncate text-fg-muted @max-[639px]:hidden" title={row.ticket}>
                  {row.ticket}
                </span>

                {#if row.project}
                  <span
                    class="flex min-w-0 items-center gap-2"
                    title="{row.project.name} · {row.project.clientName}"
                  >
                    <ColorDot color={row.project.color} />
                    <span class="truncate">
                      {row.project.name}
                      <span class="text-fg-muted">{row.project.clientName}</span>
                    </span>
                  </span>
                {:else}
                  <span><Pill variant="warning">No project</Pill></span>
                {/if}

                <span class="truncate text-fg-muted @max-[759px]:hidden" title={row.activity?.name}>
                  {row.activity?.name ?? ''}
                </span>

                <span class="whitespace-nowrap text-fg-muted tabular-nums">{timeRange(row)}</span>

                <span class="text-right tabular-nums">{formatHm(row.seconds ?? 0)}</span>

                <!-- Hidden with opacity, so the buttons stay in the tab order and nothing shifts. -->
                <span
                  class="flex justify-end opacity-0 transition-opacity duration-[120ms] group-focus-within:opacity-100 group-hover:opacity-100"
                >
                  <IconButton
                    icon={Play}
                    label="Continue"
                    size="compact"
                    onclick={() => act(() => api.continueEntry(row.id))}
                  />
                  <IconButton
                    icon={Pencil}
                    label="Edit"
                    size="compact"
                    onclick={() => openEditEntry(row.id)}
                  />
                  <IconButton
                    icon={Trash}
                    label="Delete"
                    size="compact"
                    onclick={() => askDelete(row)}
                  />
                </span>
              </li>
            {/each}
          </ul>
        </section>
      {/each}
    {/if}

    {#if snapshot.hasOlder}
      <div class="mt-6 flex justify-center">
        <Button variant="ghost" disabled={loading} onclick={loadOlder}>Load older entries</Button>
      </div>
    {/if}
  </div>
{/if}
