<script lang="ts">
  import ClipboardPaste from '@lucide/svelte/icons/clipboard-paste'
  import Folder from '@lucide/svelte/icons/folder'
  import Plus from '@lucide/svelte/icons/plus'
  import { untrack } from 'svelte'
  import { api } from '../api'
  import Button from '../components/Button.svelte'
  import ColorDot from '../components/ColorDot.svelte'
  import ColorSwatches from '../components/ColorSwatches.svelte'
  import ConfirmDialog from '../components/ConfirmDialog.svelte'
  import EmptyState from '../components/EmptyState.svelte'
  import InlineNameField from '../components/InlineNameField.svelte'
  import MenuButton, { type MenuItem } from '../components/MenuButton.svelte'
  import Pill from '../components/Pill.svelte'
  import Popover from '../components/Popover.svelte'
  import Switch from '../components/Switch.svelte'
  import TextField from '../components/TextField.svelte'
  import View from '../components/View.svelte'
  import { entryCount } from '../format'
  import { act, app, isInlineError, mutate, toast } from '../state/app.svelte'
  import { catalog, loadCatalog } from '../state/catalog.svelte'
  import { filterCatalog } from '../tree'
  import type { Client, Project } from '../types'
  import ProjectDialog from './ProjectDialog.svelte'
  import TidigImportDialog from './TidigImportDialog.svelte'

  type Kind = 'client' | 'project'
  // The one inline editor that is open, if any. Starting another replaces it.
  type Editor =
    | { kind: 'addClient' }
    | { kind: 'renameClient'; id: number }
    | { kind: 'addProject'; clientId: number }

  let editor = $state<Editor | null>(null)
  let text = $state('')
  let error = $state<string | null>(null)
  // The colour of the project being added; `null` lets the backend pick one.
  let color = $state<string | null>(null)
  let swatchButton = $state<HTMLButtonElement | null>(null)
  let swatchesOpen = $state(false)
  let projectNameInput = $state<HTMLInputElement | null>(null)

  let editing = $state<Project | null>(null)
  let deleting = $state<{ kind: Kind; id: number; name: string } | null>(null)

  // Reload when the view opens, after every change (each one refreshes the
  // snapshot), when another process wrote, and when the switch is flipped.
  $effect(() => {
    void app.snapshot
    void catalog.showArchived
    untrack(() => void loadCatalog())
  })

  // From this many clients on, the list gets a filter.
  const FILTER_FROM = 9

  let importing = $state(false)

  const clients = $derived(catalog.data?.clients ?? [])
  const filterable = $derived(
    clients.length >= FILTER_FROM || catalog.filter !== '' || catalog.onlyWithProjects,
  )
  const shown = $derived(
    filterable ? filterCatalog(clients, catalog.filter, catalog.onlyWithProjects) : clients,
  )

  function begin(next: Editor, initial = '') {
    editor = next
    text = initial
    error = null
    color = null
    swatchesOpen = false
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
      if (current.kind === 'addClient') await mutate(() => api.createClient(name))
      else if (current.kind === 'renameClient') await mutate(() => api.renameClient(current.id, name))
      else await mutate(() => api.createProject(current.clientId, name, color))
      cancel()
    } catch (reason) {
      // The editor stays open with its text; the core's message goes beneath it.
      if (isInlineError(reason)) error = reason.message
    }
  }

  async function setArchived(kind: Kind, id: number, name: string, archived: boolean) {
    const done = await act(() =>
      kind === 'client' ? api.setClientArchived(id, archived) : api.setProjectArchived(id, archived),
    )
    // With archived items hidden the item just vanished: say so, and offer the way back.
    if (done && archived && !catalog.showArchived) {
      toast(`Archived ${name}`, 'info', {
        label: 'Undo',
        run: () => void setArchived(kind, id, name, false),
      })
    }
  }

  // Delete is always offered. Whether it is allowed is the core's rule; when
  // it refuses, its message is shown as a toast.
  function confirmDelete() {
    const target = deleting
    if (!target) return
    void act(() => (target.kind === 'client' ? api.deleteClient(target.id) : api.deleteProject(target.id)))
  }

  function clientMenu(client: Client): MenuItem[] {
    return [
      { label: 'Rename', onselect: () => begin({ kind: 'renameClient', id: client.id }, client.name) },
      {
        label: client.archived ? 'Unarchive' : 'Archive',
        onselect: () => void setArchived('client', client.id, client.name, !client.archived),
      },
      {
        label: 'Delete',
        danger: true,
        onselect: () => (deleting = { kind: 'client', id: client.id, name: client.name }),
      },
    ]
  }

  function projectMenu(project: Project): MenuItem[] {
    return [
      { label: 'Edit', onselect: () => (editing = project) },
      {
        label: project.archived ? 'Unarchive' : 'Archive',
        onselect: () => void setArchived('project', project.id, project.name, !project.archived),
      },
      {
        label: 'Delete',
        danger: true,
        onselect: () => (deleting = { kind: 'project', id: project.id, name: project.name }),
      },
    ]
  }
</script>

<View title="Projects">
  {#snippet actions()}
    <Switch label="Show archived" bind:checked={catalog.showArchived} />
    <Button icon={ClipboardPaste} onclick={() => (importing = true)}>Import from Tidig…</Button>
    <Button icon={Plus} onclick={() => begin({ kind: 'addClient' })}>Add client</Button>
  {/snippet}

  <p class="pt-1 text-small text-fg-muted">
    Names are exported exactly as written. They must match the names in Tidig.
  </p>

  {#if filterable}
    <div class="mt-4 flex items-center gap-4">
      <TextField
        compact
        class="w-[260px]"
        aria-label="Filter clients and projects"
        placeholder="Filter clients and projects"
        bind:value={catalog.filter}
      />
      <div class="flex-1"></div>
      <Switch label="Only clients with projects" bind:checked={catalog.onlyWithProjects} />
    </div>
  {/if}

  {#if catalog.data}
    {#if editor?.kind === 'addClient'}
      <section class="mt-6" aria-label="New client">
        <div class="flex min-h-8 items-start">
          <InlineNameField
            label="Client name"
            placeholder="Client name"
            class="text-section font-semibold"
            bind:value={text}
            {error}
            onsave={save}
            oncancel={cancel}
          />
        </div>
      </section>
    {:else if clients.length === 0}
      <EmptyState icon={Folder} title="No clients yet" detail="Add a client, then add its projects.">
        <Button icon={Plus} onclick={() => begin({ kind: 'addClient' })}>Add client</Button>
      </EmptyState>
    {/if}

    {#if clients.length > 0 && shown.length === 0 && editor?.kind !== 'addClient'}
      <p class="mt-6 text-fg-muted">No client or project matches.</p>
    {/if}

    {#each shown as { client, projects } (client.id)}
      <section class="mt-6" aria-labelledby="client-{client.id}">
        <div class="flex min-h-8 items-start gap-2 pr-[7px] pb-1.5">
          {#if editor?.kind === 'renameClient' && editor.id === client.id}
            <InlineNameField
              label="Client name"
              class="text-section font-semibold"
              bind:value={text}
              {error}
              onsave={save}
              oncancel={cancel}
            />
          {:else}
            <h2
              id="client-{client.id}"
              class={[
                'min-w-0 truncate py-1 text-section font-semibold',
                client.archived && 'text-fg-muted',
              ]}
              title={client.name}
            >
              {client.name}
            </h2>
            {#if client.archived}
              <Pill class="mt-1.5">Archived</Pill>
            {/if}
            <div class="flex-1"></div>
          {/if}
          <Button
            variant="ghost"
            size="compact"
            icon={Plus}
            aria-label="Add project to {client.name}"
            onclick={() => begin({ kind: 'addProject', clientId: client.id })}
          >
            Project
          </Button>
          <MenuButton label="Actions for {client.name}" items={clientMenu(client)} />
        </div>

        <ul class="overflow-hidden rounded-card border border-hairline">
          {#each projects as { project, entryCount: count } (project.id)}
            <li class="flex h-10 items-center gap-2.5 border-b border-hairline pr-1.5 pl-3.5 last:border-b-0">
              <ColorDot color={project.color} />
              <span
                class={['min-w-0 truncate', project.archived && 'text-fg-muted']}
                title={project.name}
              >
                {project.name}
              </span>
              {#if project.archived}
                <Pill>Archived</Pill>
              {/if}
              <div class="flex-1"></div>
              <span class="shrink-0 text-fg-muted tabular-nums">{entryCount(count)}</span>
              <MenuButton label="Actions for {project.name}" items={projectMenu(project)} />
            </li>
          {/each}

          {#if editor?.kind === 'addProject' && editor.clientId === client.id}
            <li
              data-inline-editor
              class="flex min-h-10 items-start gap-2 border-b border-hairline py-1.5 pr-3 pl-2 last:border-b-0"
            >
              <button
                bind:this={swatchButton}
                type="button"
                aria-label="Colour"
                title="Colour"
                aria-haspopup="dialog"
                aria-expanded={swatchesOpen}
                onclick={() => (swatchesOpen = !swatchesOpen)}
                class="flex size-7 shrink-0 items-center justify-center rounded-control hover:bg-hover"
              >
                {#if color}
                  <ColorDot {color} class="size-3" />
                {:else}
                  <!-- No colour chosen: the next one from the palette is assigned. -->
                  <span class="size-3 rounded-full border border-dashed border-strong"></span>
                {/if}
              </button>
              <InlineNameField
                label="Project name"
                placeholder="Project name"
                bind:ref={projectNameInput}
                bind:value={text}
                {error}
                onsave={save}
                oncancel={cancel}
              />
            </li>
          {:else if projects.length === 0}
            <li class="flex h-10 items-center px-3.5 text-fg-muted">No projects yet</li>
          {/if}
        </ul>
      </section>
    {/each}
  {/if}
</View>

<Popover bind:open={swatchesOpen} anchor={swatchButton} label="Colour">
  <div data-inline-editor class="w-[196px] p-3">
    <ColorSwatches
      label="Colour"
      colors={catalog.colors}
      value={color}
      onchange={(next) => (color = next)}
    />
    <div class="mt-3 flex justify-end">
      <Button
        size="compact"
        onclick={() => {
          swatchesOpen = false
          projectNameInput?.focus()
        }}
      >
        Done
      </Button>
    </div>
  </div>
</Popover>

{#if editing}
  <ProjectDialog
    project={editing}
    clients={clients
      .map(({ client }) => client)
      .filter((client) => !client.archived || client.id === editing?.clientId)}
    colors={catalog.colors}
    onclose={() => (editing = null)}
  />
{/if}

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
