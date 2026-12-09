<script lang="ts">
  import Download from '@lucide/svelte/icons/download'
  import TriangleAlert from '@lucide/svelte/icons/triangle-exclamation-point'
  import { untrack } from 'svelte'
  import { api } from '../api'
  import Button from '../components/Button.svelte'
  import DateField from '../components/DateField.svelte'
  import EmptyState from '../components/EmptyState.svelte'
  import Icon from '../components/Icon.svelte'
  import SegmentedControl from '../components/SegmentedControl.svelte'
  import View from '../components/View.svelte'
  import { exportedMessage, PERIODS, periodAfterDateChange, skippedHeading, summaryLine, type Period } from '../exportText'
  import { formatHm, shortDate, timeRange } from '../format'
  import { app, errorMessage, isInlineError, toast } from '../state/app.svelte'
  import { openEditEntry } from '../state/entryDialog.svelte'
  import { exportView as view } from '../state/export.svelte'

  /** How many skipped entries are listed before "Show all". */
  const SKIPPED_SHOWN = 5
  const isMac = navigator.userAgent.includes('Mac')

  let exporting = $state(false)

  const today = $derived(app.snapshot?.today ?? null)

  // Presets are computed by the backend for today: fetch them when the view
  // first opens and again when the date changes. A selected preset follows.
  $effect(() => {
    if (today === null) return
    untrack(() => void loadPresets())
  })

  async function loadPresets() {
    try {
      view.presets = await api.exportPresets()
    } catch (error) {
      toast(errorMessage(error), 'error')
      return
    }
    if (view.period !== 'custom') selectPeriod(view.period)
  }

  function selectPeriod(period: Period) {
    view.period = period
    if (period === 'custom' || !view.presets) return
    view.from = view.presets[period].from
    view.to = view.presets[period].to
  }

  // The preview always shows what would be written right now: reload it when
  // the dates change and whenever the data does (each refresh brings a new snapshot).
  $effect(() => {
    const [from, to] = [view.from, view.to]
    void app.snapshot
    if (from === '' || to === '') return
    untrack(() => void loadPreview(from, to))
  })

  async function loadPreview(from: string, to: string) {
    try {
      const preview = await api.exportPreview(from, to)
      // An answer for dates that have changed in the meantime is stale.
      if (from !== view.from || to !== view.to) return
      view.preview = preview
      view.error = null
    } catch (error) {
      if (from !== view.from || to !== view.to) return
      view.preview = null
      if (isInlineError(error)) view.error = error.message
      else toast(errorMessage(error), 'error')
    }
  }

  function onDateChange() {
    view.period = periodAfterDateChange(view.period, view.presets, view.from, view.to)
  }

  const preview = $derived(view.preview)
  const skipped = $derived(
    view.showAllSkipped ? (preview?.skipped ?? []) : (preview?.skipped ?? []).slice(0, SKIPPED_SHOWN),
  )
  const canExport = $derived(preview !== null && !exporting)

  async function exportCsv() {
    if (!canExport) return
    exporting = true
    try {
      const path = await api.chooseExportPath(await api.exportDefaultPath())
      if (path === null) return
      const result = await api.exportCsv(view.from, view.to, path)
      toast(exportedMessage(result.rowCount, result.totalHoursText), 'info', {
        label: isMac ? 'Show in Finder' : 'Show in folder',
        run: () => void api.revealFile(result.path).catch((error) => toast(errorMessage(error), 'error')),
      })
    } catch (error) {
      toast(errorMessage(error), 'error')
    } finally {
      exporting = false
    }
  }

  // Cmd+E exports while this view is open.
  function onKeyDown(event: KeyboardEvent) {
    if (!(event.metaKey || event.ctrlKey) || event.altKey || event.shiftKey) return
    if (event.key.toLowerCase() !== 'e' || document.querySelector('dialog[open]')) return
    event.preventDefault()
    void exportCsv()
  }
</script>

<svelte:window onkeydown={onKeyDown} />

<View title="Export" scroll={false}>
  {#snippet actions()}
    <Button variant="primary" icon={Download} disabled={!canExport} onclick={exportCsv}>
      Export CSV…
    </Button>
  {/snippet}

  <div class="flex shrink-0 flex-wrap items-center gap-x-3 gap-y-2 pt-1">
    <SegmentedControl label="Period" options={PERIODS} value={view.period} onchange={selectPeriod} />
    <div class="flex items-center gap-2">
      <DateField ariaLabel="From" class="w-[150px]" bind:value={view.from} onchange={onDateChange} invalid={view.error !== null} />
      <span class="text-fg-muted" aria-hidden="true">–</span>
      <DateField ariaLabel="To" class="w-[150px]" bind:value={view.to} onchange={onDateChange} invalid={view.error !== null} />
    </div>
    {#if view.error}
      <p role="alert" class="text-danger">{view.error}</p>
    {/if}
  </div>

  {#if preview}
    {#if preview.skipped.length > 0}
      <section
        aria-labelledby="skipped-heading"
        class="mt-4 shrink-0 rounded-card border border-warning-border bg-warning-soft px-3.5 py-2.5"
      >
        <h2 id="skipped-heading" class="flex items-center gap-2 font-medium">
          <Icon icon={TriangleAlert} class="text-warning" />
          {skippedHeading(preview.skipped.length)}
        </h2>
        <ul class="mt-1.5">
          {#each skipped as { entry, reason } (entry.id)}
            <li class="grid min-h-7 grid-cols-[92px_112px_minmax(0,1fr)_auto_56px] items-center gap-3">
              <span class="tabular-nums">{shortDate(entry.date, app.snapshot?.today ?? entry.date)}</span>
              <span class="whitespace-nowrap text-fg-muted tabular-nums">{timeRange(entry)}</span>
              {#if entry.description}
                <span class="truncate" title={entry.description}>{entry.description}</span>
              {:else}
                <span class="truncate text-fg-muted">No description</span>
              {/if}
              <span class="whitespace-nowrap text-fg-muted">
                {reason === 'noProject' ? 'No project' : 'Timer is running'}
              </span>
              <span class="flex justify-end">
                {#if reason === 'noProject'}
                  <!-- Fix it here: once it has a project it moves into the table. -->
                  <Button
                    variant="ghost"
                    size="compact"
                    aria-label="Edit {entry.description || 'entry'}"
                    onclick={() => openEditEntry(entry.id)}
                  >
                    Edit
                  </Button>
                {/if}
              </span>
            </li>
          {/each}
        </ul>
        {#if preview.skipped.length > SKIPPED_SHOWN}
          <Button
            variant="ghost"
            size="compact"
            class="mt-1 -ml-2.5"
            aria-expanded={view.showAllSkipped}
            onclick={() => (view.showAllSkipped = !view.showAllSkipped)}
          >
            {view.showAllSkipped ? 'Show fewer' : 'Show all'}
          </Button>
        {/if}
      </section>
    {/if}

    {#if preview.rows.length === 0}
      <!-- The button stays enabled: an empty period writes a header-only file, as ttsync would. -->
      <EmptyState icon={Download} title="Nothing to export in this period" />
    {:else}
      <!-- The table scrolls inside its own area, in both directions; its text can be selected and copied. -->
      <div class="mt-4 min-h-[120px] shrink overflow-auto rounded-card border border-hairline">
        <table class="selectable w-full min-w-[760px] border-separate border-spacing-0 text-left">
          <thead>
            <tr>
              {#each preview.header as heading (heading)}
                <th
                  scope="col"
                  class="sticky top-0 h-8 border-b border-hairline bg-subtle px-1.5 text-caption font-medium whitespace-nowrap text-fg-muted uppercase first:pl-3.5"
                >
                  {heading}
                </th>
              {/each}
              <th
                scope="col"
                title="Actual time. Not part of the file."
                class="sticky top-0 h-8 border-b border-hairline bg-subtle pr-3.5 pl-1.5 text-right text-caption font-medium whitespace-nowrap text-fg-muted uppercase"
              >
                Tracked
              </th>
            </tr>
          </thead>
          <tbody>
            {#each preview.rows as row (row.entryId)}
              <tr class="group">
                {#each row.fields as field, column (column)}
                  <td
                    title={column === 7 ? field : undefined}
                    class={[
                      'h-8 border-b border-hairline px-1.5 whitespace-nowrap group-last:border-b-0 first:pl-3.5',
                      // Date and hours are numbers; the description takes what is left.
                      column === 0 || column === 2 ? 'tabular-nums' : '',
                      column === 7 ? 'w-full max-w-0 truncate' : '',
                    ]}
                  >
                    {field}
                  </td>
                {/each}
                <td
                  class="h-8 border-b border-hairline pr-3.5 pl-1.5 text-right whitespace-nowrap text-fg-muted tabular-nums group-last:border-b-0"
                >
                  {formatHm(row.seconds)}
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
      <p class="mt-3 shrink-0 text-fg-muted tabular-nums">
        {summaryLine(preview.rows.length, preview.totalHoursText, preview.totalSeconds)}
      </p>
    {/if}
  {/if}
</View>
