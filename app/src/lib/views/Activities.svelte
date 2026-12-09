<script lang="ts">
  import ClipboardPaste from '@lucide/svelte/icons/clipboard-paste'
  import Plus from '@lucide/svelte/icons/plus'
  import { untrack } from 'svelte'
  import { api } from '../api'
  import Button from '../components/Button.svelte'
  import ConfirmDialog from '../components/ConfirmDialog.svelte'
  import InlineNameField from '../components/InlineNameField.svelte'
  import MenuButton, { type MenuItem } from '../components/MenuButton.svelte'
  import Pill from '../components/Pill.svelte'
  import Switch from '../components/Switch.svelte'
  import View from '../components/View.svelte'
  import { entryCount } from '../format'
  import { act, app, isInlineError, mutate, toast } from '../state/app.svelte'
  import { catalog, loadCatalog } from '../state/catalog.svelte'
  import type { Activity } from '../types'
  import TidigImportDialog from './TidigImportDialog.svelte'

  // The one inline editor that is open, if any.
  type Editor = { kind: 'add' } | { kind: 'rename'; id: number }

  let editor = $state<Editor | null>(null)
  let text = $state('')
  let error = $state<string | null>(null)
  let deleting = $state<Activity | null>(null)
  let importing = $state(false)

  $effect(() => {
    void app.snapshot
    void catalog.showArchived
    untrack(() => void loadCatalog())
  })

  const activities = $derived(catalog.data?.activities ?? [])
  const defaultId = $derived(catalog.data?.defaultActivityId ?? null)

  function begin(next: Editor, initial = '') {
    editor = next
    text = initial
    error = null
  }

  function cancel() {
    editor = null
    error = null
  }

  async function save() {
    const current = editor
    if (!current) return
    const name = text
    try {
      if (current.kind === 'add') await mutate(() => api.createActivity(name))
      else await mutate(() => api.renameActivity(current.id, name))
      cancel()
    } catch (reason) {
      if (isInlineError(reason)) error = reason.message
    }
  }

  async function setArchived(activity: Activity, archived: boolean) {
    const done = await act(() => api.setActivityArchived(activity.id, archived))
    if (done && archived && !catalog.showArchived) {
      toast(`Archived ${activity.name}`, 'info', {
        label: 'Undo',
        run: () => void setArchived(activity, false),
      })
    }
  }

  function confirmDelete() {
    const target = deleting
    if (target) void act(() => api.deleteActivity(target.id))
  }

  function menu(activity: Activity): MenuItem[] {
    const items: MenuItem[] = [
      { label: 'Rename', onselect: () => begin({ kind: 'rename', id: activity.id }, activity.name) },
    ]
    if (activity.id !== defaultId) {
      items.push({
        label: 'Make default',
        onselect: () => void act(() => api.setDefaultActivity(activity.id)),
      })
    }
    items.push(
      {
        label: activity.archived ? 'Unarchive' : 'Archive',
        onselect: () => void setArchived(activity, !activity.archived),
      },
      { label: 'Delete', danger: true, onselect: () => (deleting = activity) },
    )
    return items
  }
</script>

<View title="Activities">
  {#snippet actions()}
    <Switch label="Show archived" bind:checked={catalog.showArchived} />
    <Button icon={ClipboardPaste} onclick={() => (importing = true)}>Import from Tidig…</Button>
    <Button icon={Plus} onclick={() => begin({ kind: 'add' })}>Add activity</Button>
  {/snippet}

  <p class="pt-1 text-small text-fg-muted">
    Names are exported exactly as written. They must match the names in Tidig.
  </p>

  {#if catalog.data}
    <ul class="mt-5 overflow-hidden rounded-card border border-hairline">
      {#if editor?.kind === 'add'}
        <li class="flex min-h-10 items-start border-b border-hairline px-2 py-1.5 last:border-b-0">
          <InlineNameField
            label="Activity name"
            placeholder="Activity name"
            bind:value={text}
            {error}
            onsave={save}
            oncancel={cancel}
          />
        </li>
      {/if}

      {#each activities as { activity, entryCount: count } (activity.id)}
        {#if editor?.kind === 'rename' && editor.id === activity.id}
          <li class="flex min-h-10 items-start border-b border-hairline px-2 py-1.5 last:border-b-0">
            <InlineNameField
              label="Activity name"
              bind:value={text}
              {error}
              onsave={save}
              oncancel={cancel}
            />
          </li>
        {:else}
          <li class="flex h-10 items-center gap-2.5 border-b border-hairline pr-1.5 pl-3.5 last:border-b-0">
            <span
              class={['min-w-0 truncate', activity.archived && 'text-fg-muted']}
              title={activity.name}
            >
              {activity.name}
            </span>
            {#if activity.id === defaultId}
              <Pill variant="accent">Default</Pill>
            {/if}
            {#if activity.archived}
              <Pill>Archived</Pill>
            {/if}
            <div class="flex-1"></div>
            <span class="shrink-0 text-fg-muted tabular-nums">{entryCount(count)}</span>
            <MenuButton label="Actions for {activity.name}" items={menu(activity)} />
          </li>
        {/if}
      {/each}

      {#if activities.length === 0 && editor?.kind !== 'add'}
        <li class="flex h-10 items-center px-3.5 text-fg-muted">No activities yet</li>
      {/if}
    </ul>

    <p class="mt-3 max-w-[560px] text-small text-fg-muted">
      The default activity is preselected for new entries and is used in the export for entries
      without an activity.
      {#if defaultId === null}
        <span class="text-warning">No default is set — the export will use "Programmering".</span>
      {/if}
    </p>
  {/if}
</View>

<TidigImportDialog bind:open={importing} />

<ConfirmDialog
  bind:open={
    () => deleting !== null,
    (open) => {
      if (!open) deleting = null
    }
  }
  title={deleting ? `Delete "${deleting.name}"?` : ''}
  confirmLabel="Delete"
  danger
  onconfirm={confirmDelete}
/>
