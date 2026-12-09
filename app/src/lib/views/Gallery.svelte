<script lang="ts">
  // Development only (`?gallery` in browser mode): every base component in
  // all its variants and states, in light and dark side by side.
  import Clock from '@lucide/svelte/icons/clock'
  import Pencil from '@lucide/svelte/icons/pencil'
  import Play from '@lucide/svelte/icons/play'
  import Plus from '@lucide/svelte/icons/plus'
  import Trash from '@lucide/svelte/icons/trash'
  import Button from '../components/Button.svelte'
  import ColorDot from '../components/ColorDot.svelte'
  import ConfirmDialog from '../components/ConfirmDialog.svelte'
  import DateField from '../components/DateField.svelte'
  import Dialog from '../components/Dialog.svelte'
  import EmptyState from '../components/EmptyState.svelte'
  import IconButton from '../components/IconButton.svelte'
  import Pill from '../components/Pill.svelte'
  import Popover from '../components/Popover.svelte'
  import SegmentedControl from '../components/SegmentedControl.svelte'
  import Select from '../components/Select.svelte'
  import TextField from '../components/TextField.svelte'
  import Toasts from '../components/Toasts.svelte'
  import Toolbar from '../components/Toolbar.svelte'
  import { toast } from '../state/app.svelte'

  const colors = ['#3B82F6', '#EF4444', '#10B981', '#F59E0B', '#8B5CF6', '#EC4899']
  const activities = [
    { value: '', label: 'No activity' },
    { value: '1', label: 'Programmering' },
    { value: '2', label: 'Möte' },
  ]
  const periods = [
    { value: 'week', label: 'This week' },
    { value: 'last', label: 'Last week' },
    { value: 'month', label: 'This month' },
    { value: 'custom', label: 'Custom' },
  ] as const

  let text = $state('Did some work')
  let activity = $state('1')
  let date = $state('2026-12-08')
  let period = $state<(typeof periods)[number]['value']>('week')
  let dialogOpen = $state(false)
  let confirmOpen = $state(false)
  let popoverOpen = $state(false)
  let popoverAnchor = $state<HTMLButtonElement | null>(null)
</script>

{#snippet section(title: string)}
  <h2 class="mt-6 mb-2 text-caption font-medium tracking-wide text-fg-muted uppercase">{title}</h2>
{/snippet}

{#snippet showcase()}
  {@render section('Button')}
  <div class="flex flex-wrap items-center gap-2">
    <Button variant="primary">Primary</Button>
    <Button>Secondary</Button>
    <Button variant="ghost">Ghost</Button>
    <Button variant="danger">Danger</Button>
    <Button variant="ghost-danger">Delete</Button>
    <Button variant="primary" icon={Plus}>Add entry</Button>
  </div>
  <div class="mt-2 flex flex-wrap items-center gap-2">
    <Button variant="primary" size="compact">Compact</Button>
    <Button size="compact" icon={Plus}>Project</Button>
    <Button variant="ghost" size="compact">Ghost</Button>
    <Button variant="primary" disabled>Disabled</Button>
    <Button disabled>Disabled</Button>
  </div>

  {@render section('IconButton')}
  <div class="flex items-center gap-1">
    <IconButton icon={Play} label="Continue" />
    <IconButton icon={Pencil} label="Edit" />
    <IconButton icon={Trash} label="Delete" tone="danger" />
    <IconButton icon={Pencil} label="Edit" size="compact" />
    <IconButton icon={Pencil} label="Edit" disabled />
  </div>

  {@render section('TextField')}
  <div class="grid max-w-[420px] grid-cols-2 gap-3">
    <TextField label="Description" bind:value={text} />
    <TextField label="Ticket" placeholder="PROJ-123" />
    <TextField label="Start" value="25:00" error={'Could not read "25:00" as a time.'} />
    <TextField label="Duration" value="1:30" hint="Ends the next day" />
    <TextField label="Compact" value="Webshop" compact />
    <TextField label="Disabled" value="Running" disabled />
  </div>

  {@render section('Select and DateField')}
  <div class="grid max-w-[420px] grid-cols-2 gap-3">
    <Select label="Activity" options={activities} bind:value={activity} />
    <DateField label="Date" bind:value={date} />
    <Select ariaLabel="Activity" variant="ghost" options={activities} bind:value={activity} />
    <Select ariaLabel="Activity" variant="ghost" muted options={activities} value="" />
  </div>

  {@render section('SegmentedControl')}
  <SegmentedControl label="Period" options={periods} bind:value={period} />

  {@render section('ColorDot and Pill')}
  <div class="flex flex-wrap items-center gap-3">
    {#each colors as color (color)}
      <ColorDot {color} />
    {/each}
    <Pill>Archived</Pill>
    <Pill variant="warning">No project</Pill>
    <Pill variant="accent">Default</Pill>
  </div>

  {@render section('EmptyState')}
  <div class="rounded-card border border-hairline">
    <EmptyState icon={Clock} title="No time tracked yet" detail="Start the timer or add an entry.">
      <Button icon={Plus}>Add entry</Button>
    </EmptyState>
  </div>

  {@render section('Toolbar')}
  <div class="rounded-card border border-hairline">
    <Toolbar title="Timer" scrolled>
      <Button icon={Plus}>Add entry</Button>
    </Toolbar>
  </div>
{/snippet}

<div class="selectable h-full overflow-auto">
  <div class="grid grid-cols-2">
    <div data-theme="light" class="min-w-0 bg-bg p-6 text-fg">
      <h1 class="text-title font-semibold">Light</h1>
      {@render showcase()}
    </div>
    <div data-theme="dark" class="min-w-0 bg-bg p-6 text-fg">
      <h1 class="text-title font-semibold">Dark</h1>
      {@render showcase()}
    </div>
  </div>

  <!-- Overlays follow the system appearance; switch it, or use ?theme=dark. -->
  <div class="border-t border-hairline bg-bg p-6 text-fg">
    <h1 class="text-title font-semibold">Overlays</h1>
    <div class="mt-3 flex flex-wrap items-center gap-2">
      <Button onclick={() => (dialogOpen = true)}>Dialog</Button>
      <Button onclick={() => (confirmOpen = true)}>ConfirmDialog</Button>
      <Button bind:ref={popoverAnchor} onclick={() => (popoverOpen = !popoverOpen)}>Popover</Button>
      <Button onclick={() => toast('Entry saved')}>Toast</Button>
      <Button onclick={() => toast('Webshop is used by 12 time entries. Archive it instead.', 'error')}>
        Error toast
      </Button>
      <Button onclick={() => toast('Archived Webshop', 'info', { label: 'Undo', run: () => toast('Restored') })}>
        Toast with action
      </Button>
    </div>
  </div>
</div>

<Dialog bind:open={dialogOpen} title="Edit time entry" width={460}>
  <TextField label="Description" bind:value={text} />
  <div class="grid grid-cols-2 gap-3">
    <Select label="Activity" options={activities} bind:value={activity} />
    <DateField label="Date" bind:value={date} />
  </div>
  {#snippet footer()}
    <Button variant="ghost-danger" class="mr-auto">Delete</Button>
    <Button onclick={() => (dialogOpen = false)}>Cancel</Button>
    <Button variant="primary" onclick={() => (dialogOpen = false)}>Save</Button>
  {/snippet}
</Dialog>

<ConfirmDialog
  bind:open={confirmOpen}
  title="Delete this entry?"
  message="09:00–10:20 · Did some work"
  confirmLabel="Delete"
  danger
  onconfirm={() => toast('Entry deleted')}
/>

<Popover bind:open={popoverOpen} anchor={popoverAnchor} width={240} label="Example">
  <div class="flex flex-col p-1">
    {#each ['Rename', 'Archive', 'Delete'] as item (item)}
      <button
        type="button"
        class="h-7 rounded-control px-2 text-left hover:bg-hover"
        onclick={() => (popoverOpen = false)}
      >
        {item}
      </button>
    {/each}
  </div>
</Popover>

<Toasts />
