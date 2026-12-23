<script lang="ts">
  import { untrack } from 'svelte'
  import { api } from '../api'
  import ActivityPicker from '../components/ActivityPicker.svelte'
  import Button from '../components/Button.svelte'
  import DateField from '../components/DateField.svelte'
  import Dialog from '../components/Dialog.svelte'
  import ProjectPicker from '../components/ProjectPicker.svelte'
  import TextField from '../components/TextField.svelte'
  import { isPopoverOpen } from '../components/overlay'
  import { app, errorMessage, refresh, toast } from '../state/app.svelte'
  import { entryDialog, requestDelete, type EntryRequest } from '../state/entryDialog.svelte'
  import { AppError, type FormCheck, type TimeField } from '../types'

  // The dialog has no logic of its own. It holds the text the user typed;
  // the backend parses times, links start, end and duration, and validates.
  let check = $state<FormCheck | null>(null)
  let open = $state(false)
  let saveError = $state<string | null>(null)
  let saving = $state(false)
  // The time field with text the backend has not seen yet.
  let dirty = $state<TimeField | null>(null)
  let pending: Promise<void> = Promise.resolve()

  const form = $derived(check?.form ?? null)

  $effect(() => {
    const request = entryDialog.request
    if (request) untrack(() => void load(request))
  })

  async function load(request: EntryRequest) {
    saveError = null
    dirty = null
    try {
      const loaded = request.kind === 'new' ? await api.entryFormNew() : await api.entryFormEdit(request.id)
      check = await api.entryFormRecalc(loaded, 'start')
      open = true
    } catch (error) {
      entryDialog.request = null
      toast(errorMessage(error), 'error')
      void refresh()
    }
  }

  function closed() {
    entryDialog.request = null
    check = null
  }

  /** Lets the backend re-derive the linked fields after `field` was committed. */
  function recalc(field: TimeField): Promise<void> {
    dirty = null
    pending = pending.then(async () => {
      if (!check) return
      try {
        check = await api.entryFormRecalc($state.snapshot(check.form), field)
      } catch (error) {
        toast(errorMessage(error), 'error')
      }
    })
    return pending
  }

  // While the user types nothing is rewritten; on leaving the field
  // the backend has a look. Enter saves, which does the same first.
  function commit(field: TimeField) {
    if (dirty === field) void recalc(field)
  }

  async function save() {
    if (!check || saving) return
    saving = true
    saveError = null
    try {
      // A time field may still hold text the backend has not seen.
      if (dirty) await recalc(dirty)
      await pending
      if (!check.canSave) return
      const saved = $state.snapshot(check.form)
      await api.entryFormSave(saved)
      // Make sure the saved entry is within the part of the list that is loaded.
      if (app.snapshot && saved.date < app.snapshot.historyFrom) app.historyFrom = saved.date
      await refresh()
      toast(saved.id === null ? 'Entry added' : 'Entry saved')
      open = false
    } catch (error) {
      if (error instanceof AppError && error.kind !== 'internal') {
        saveError = error.message
        if (error.kind === 'notFound') void refresh()
      } else {
        toast(errorMessage(error), 'error')
      }
    } finally {
      saving = false
    }
  }

  // Listens on the window, because after a click on an empty part of the
  // dialog the focus is on the body, outside the dialog.
  function onKeyDown(event: KeyboardEvent) {
    // A held key must not save: it may be the Enter that opened the dialog or
    // picked a project.
    if (event.key !== 'Enter' || event.isComposing || event.repeat) return
    if (!open || entryDialog.pendingDelete) return
    // Cmd+Enter saves from anywhere. Enter alone belongs to an open popover
    // and to the buttons in the footer; on a picker, Space opens it.
    if (!event.metaKey && !event.ctrlKey) {
      if (event.defaultPrevented || isPopoverOpen()) return
      const button = event.target instanceof Element ? event.target.closest('button') : null
      if (button && !button.hasAttribute('aria-haspopup')) return
    }
    event.preventDefault()
    void save()
  }

  function askDelete() {
    if (!form || form.id === null) return
    const range = `${form.startText}–${form.running ? '…' : form.endText}`
    requestDelete({
      id: form.id,
      summary: `${range} · ${form.meta.description || 'No description'}`,
      onDeleted: () => (open = false),
    })
  }
</script>

<svelte:window onkeydown={onKeyDown} />

{#if check && form}
  <Dialog
    bind:open
    title={form.id === null ? 'Add time entry' : 'Edit time entry'}
    width={460}
    onclose={closed}
  >
    <!-- svelte-ignore a11y_autofocus -->
    <TextField label="Description" bind:value={form.meta.description} autofocus />

    <div class="grid grid-cols-2 gap-3">
      <TextField label="Ticket" bind:value={form.meta.ticket} />
      <ProjectPicker
        label="Project"
        variant="field"
        tree={app.snapshot?.tree ?? []}
        value={form.meta.projectId}
        current={form.project}
        onchange={(id) => (form.meta.projectId = id)}
      />
    </div>

    <div class="grid grid-cols-2 gap-3">
      <ActivityPicker
        label="Activity"
        variant="field"
        activities={app.snapshot?.activities ?? []}
        value={form.meta.activityId}
        current={form.activity}
        onchange={(id) => (form.meta.activityId = id)}
      />
      <DateField label="Date" bind:value={form.date} onchange={() => recalc('start')} />
    </div>

    <div>
      <div class="grid grid-cols-3 items-start gap-3">
        <TextField
          label="Start"
          class="tabular-nums"
          bind:value={form.startText}
          error={check.startError}
          oninput={() => (dirty = 'start')}
          onblur={() => commit('start')}
        />
        {#if form.running}
          <TextField label="End" value="Running" disabled />
          <TextField label="Duration" value="Running" disabled />
        {:else}
          <TextField
            label="End"
            class="tabular-nums"
            bind:value={form.endText}
            error={check.endError}
            oninput={() => (dirty = 'end')}
            onblur={() => commit('end')}
          />
          <TextField
            label="Duration"
            class="tabular-nums"
            bind:value={form.durationText}
            error={check.durationError}
            oninput={() => (dirty = 'duration')}
            onblur={() => commit('duration')}
          />
        {/if}
      </div>
      {#if check.endsNextDay}
        <p class="mt-2 text-small text-fg-muted">Ends the next day</p>
      {/if}
      {#if check.longWarning}
        <p class="mt-2 text-small text-warning">That is more than 16 hours — is it right?</p>
      {/if}
    </div>

    {#if saveError}
      <p role="alert" class="text-danger">{saveError}</p>
    {/if}

    {#snippet footer()}
      {#if form.id !== null}
        <Button variant="ghost-danger" class="mr-auto -ml-2" onclick={askDelete}>Delete</Button>
      {/if}
      <Button onclick={() => (open = false)}>Cancel</Button>
      <Button variant="primary" disabled={!check?.canSave || saving} onclick={save}>Save</Button>
    {/snippet}
  </Dialog>
{/if}
