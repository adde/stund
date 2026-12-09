<script lang="ts">
  import Check from '@lucide/svelte/icons/check'
  import ChevronDown from '@lucide/svelte/icons/chevron-down'
  import Folder from '@lucide/svelte/icons/folder'
  import Search from '@lucide/svelte/icons/search'
  import { app } from '../state/app.svelte'
  import { filterTree } from '../tree'
  import type { ClientWithProjects, Project, ProjectRef } from '../types'
  import Button from './Button.svelte'
  import ColorDot from './ColorDot.svelte'
  import Icon from './Icon.svelte'
  import Popover from './Popover.svelte'

  type Props = {
    /** Non-archived clients and projects. */
    tree: ClientWithProjects[]
    value: number | null
    /** Labels the trigger when the selected project is archived and therefore not in `tree`. */
    current?: ProjectRef | null
    /** A visible label above the trigger. */
    label?: string
    /** `ghost` has no border or background until hovered. */
    variant?: 'field' | 'ghost'
    onchange: (id: number | null) => void
  }
  let { tree, value, current = null, label, variant = 'ghost', onchange }: Props = $props()

  type Option = { id: number | null; project: Project | null; index: number }
  type Row = { header: string } | Option

  const uid = $props.id()
  let open = $state(false)
  let query = $state('')
  let highlighted = $state(0)
  let trigger = $state<HTMLButtonElement | null>(null)
  let input = $state<HTMLInputElement>()
  let list = $state<HTMLDivElement>()

  // What the trigger shows.
  const selected = $derived.by((): { name: string; color: string; clientName: string } | null => {
    if (value === null) return null
    for (const { client, projects } of tree) {
      const project = projects.find((candidate) => candidate.id === value)
      if (project) return { name: project.name, color: project.color, clientName: client.name }
    }
    return current?.id === value ? current : null
  })

  // The panel's rows: "No project" (unless searching), then each client's
  // name as a header followed by its projects.
  const rows = $derived.by((): Row[] => {
    const result: Row[] = []
    let index = 0
    if (query.trim() === '') result.push({ id: null, project: null, index: index++ })
    for (const { client, projects } of filterTree(tree, query)) {
      if (projects.length === 0) continue
      result.push({ header: client.name })
      for (const project of projects) result.push({ id: project.id, project, index: index++ })
    }
    return result
  })
  const options = $derived(rows.filter((row): row is Option => !('header' in row)))
  const optionId = (index: number) => `${uid}-option-${index}`

  function toggle() {
    if (open) {
      open = false
      return
    }
    query = ''
    open = true
    highlighted = Math.max(0, options.findIndex((option) => option.id === value))
  }

  // Typing always goes to the search input.
  $effect(() => {
    if (open) input?.focus()
  })

  $effect(() => {
    if (!open) return
    const id = optionId(highlighted)
    list?.querySelector(`#${CSS.escape(id)}`)?.scrollIntoView({ block: 'nearest' })
  })

  function choose(id: number | null) {
    open = false
    trigger?.focus()
    if (id !== value) onchange(id)
  }

  function onKeyDown(event: KeyboardEvent) {
    if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault()
      if (options.length === 0) return
      const step = event.key === 'ArrowDown' ? 1 : -1
      highlighted = (highlighted + step + options.length) % options.length
    } else if (event.key === 'Enter') {
      event.preventDefault()
      const option = options[highlighted]
      if (option) choose(option.id)
    }
  }

  function goToProjects() {
    open = false
    app.view = 'projects'
  }
</script>

<div class={['flex min-w-0 flex-col gap-1', variant === 'field' && 'w-full']}>
  {#if label}
    <span id="{uid}-label" class="text-small text-fg-muted">{label}</span>
  {/if}
  <button
    bind:this={trigger}
    type="button"
    aria-haspopup="listbox"
    aria-expanded={open}
    aria-label={selected ? `Project: ${selected.name}, ${selected.clientName}` : 'Project: none'}
    title={selected ? `${selected.name} · ${selected.clientName}` : undefined}
    onclick={toggle}
    class={[
      'flex min-w-0 items-center gap-2 rounded-control text-left text-body',
      'transition-colors duration-[120ms] ease-out',
      variant === 'field'
        ? 'h-8 w-full border border-strong bg-subtle pr-2 pl-2.5'
        : 'h-7 max-w-[260px] px-2 hover:bg-hover active:bg-active',
    ]}
  >
    {#if selected}
      <ColorDot color={selected.color} />
      <span class="min-w-0 flex-1 truncate">
        {selected.name}
        <span class="text-fg-muted">{selected.clientName}</span>
      </span>
    {:else}
      <Icon icon={Folder} class="text-fg-muted" />
      <span class="min-w-0 flex-1 truncate text-fg-muted">Project</span>
    {/if}
    <Icon icon={ChevronDown} size={14} class="text-fg-muted" />
  </button>
</div>

<Popover bind:open anchor={trigger} width={300} maxHeight={340} label="Choose a project">
  {#if tree.length === 0}
    <div class="flex flex-col items-center gap-3 px-4 py-6 text-center">
      <p class="text-fg-muted">No projects yet</p>
      <Button size="compact" onclick={goToProjects}>Go to Projects</Button>
    </div>
  {:else}
    <div class="flex shrink-0 items-center gap-2 border-b border-hairline px-3">
      <Icon icon={Search} class="text-fg-muted" />
      <!-- A combobox: the focus stays here while the arrow keys move the highlight in the list. -->
      <input
        bind:this={input}
        bind:value={query}
        type="text"
        role="combobox"
        aria-label="Find project or client"
        aria-expanded="true"
        aria-controls="{uid}-list"
        aria-autocomplete="list"
        aria-activedescendant={options[highlighted] ? optionId(highlighted) : undefined}
        placeholder="Find project or client"
        autocomplete="off"
        spellcheck="false"
        oninput={() => (highlighted = 0)}
        onkeydown={onKeyDown}
        class="h-9 min-w-0 flex-1 bg-transparent text-body text-fg focus-visible:outline-none"
      />
    </div>
    <div
      bind:this={list}
      id="{uid}-list"
      role="listbox"
      aria-label="Projects"
      class="min-h-0 flex-1 overflow-y-auto p-1"
    >
      {#each rows as row ('header' in row ? `h-${row.header}` : `o-${row.id}`)}
        {#if 'header' in row}
          <div
            role="presentation"
            class="truncate px-2 pt-2 pb-1 text-caption font-medium tracking-wide text-fg-muted uppercase"
            title={row.header}
          >
            {row.header}
          </div>
        {:else}
          <!-- Selected with the keyboard through the search input above. -->
          <!-- svelte-ignore a11y_click_events_have_key_events -->
          <div
            id={optionId(row.index)}
            role="option"
            tabindex="-1"
            aria-selected={row.id === value}
            onclick={() => choose(row.id)}
            onpointermove={() => (highlighted = row.index)}
            class={[
              'flex h-7 items-center gap-2 rounded-control px-2',
              row.index === highlighted && 'bg-accent-soft',
            ]}
          >
            {#if row.project}
              <ColorDot color={row.project.color} />
              <span class="min-w-0 flex-1 truncate" title={row.project.name}>{row.project.name}</span>
            {:else}
              <span class="min-w-0 flex-1 truncate text-fg-muted">No project</span>
            {/if}
            {#if row.id === value}
              <Icon icon={Check} class="text-accent" />
            {/if}
          </div>
        {/if}
      {/each}
      {#if options.length === 0}
        <p class="px-2 py-3 text-center text-fg-muted">No matches</p>
      {/if}
    </div>
  {/if}
</Popover>
