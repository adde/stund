<script lang="ts">
  import Hash from '@lucide/svelte/icons/hash'
  import Play from '@lucide/svelte/icons/play'
  import Square from '@lucide/svelte/icons/square'
  import X from '@lucide/svelte/icons/x'
  import { onMount, untrack } from 'svelte'
  import { api } from '../api'
  import { formatHms } from '../format'
  import { act, app } from '../state/app.svelte'
  import { openEditEntry } from '../state/entryDialog.svelte'
  import { timer } from '../state/timer.svelte'
  import { EMPTY_META, followDefault, metaOf, pruneDraft, sameMeta, syncBuffer } from '../timerBuffer'
  import type { EntryMeta, Snapshot } from '../types'
  import ActivityPicker from './ActivityPicker.svelte'
  import ConfirmDialog from './ConfirmDialog.svelte'
  import Icon from './Icon.svelte'
  import IconButton from './IconButton.svelte'
  import ProjectPicker from './ProjectPicker.svelte'

  const snapshot = $derived(app.snapshot)
  const running = $derived(snapshot?.running ?? null)
  // Idle: the draft for the next timer. Running: the edit buffer of the running entry.
  const fields = $derived(running ? timer.buffer : timer.draft)

  let descriptionInput = $state<HTMLInputElement>()
  let confirmDiscard = $state(false)
  // Whether the description or ticket input has the focus. Not reactive on purpose.
  let textFocused = false

  /** The default activity, if it can be offered (it may be archived). */
  function defaultActivity(from: Snapshot | null): number | null {
    const id = from?.defaultActivityId ?? null
    return from?.activities.some((activity) => activity.id === id) ? id : null
  }

  // The description is the largest target on the screen and has the focus
  // when the view opens.
  onMount(() => descriptionInput?.focus())

  // A new timer starts with the default activity, and a draft that still
  // has it follows when another activity is made the default.
  $effect(() => {
    if (!snapshot) return
    const current = defaultActivity(snapshot)
    untrack(() => {
      if (timer.draftReady) {
        timer.draft = followDefault(timer.draft, timer.draftDefault, current)
      } else {
        timer.draft = { ...timer.draft, activityId: current }
        timer.draftReady = true
      }
      timer.draftDefault = current
    })
  })

  // A project or activity that was archived or deleted leaves the draft.
  $effect(() => {
    if (!snapshot) return
    untrack(() => {
      timer.draft = pruneDraft(timer.draft, snapshot)
    })
  })

  // Each new snapshot overwrites the buffer, except while the user is typing.
  $effect(() => {
    const current = running
    untrack(() => {
      timer.buffer = syncBuffer(timer.buffer, current, textFocused, timer.bufferId)
      timer.bufferId = current?.id ?? null
    })
  })

  function edit(change: Partial<EntryMeta>) {
    if (running) timer.buffer = { ...timer.buffer, ...change }
    else timer.draft = { ...timer.draft, ...change }
  }

  async function start() {
    const meta = $state.snapshot(timer.draft)
    if (await act(() => api.startTimer(meta))) {
      timer.draft = { ...EMPTY_META, activityId: defaultActivity(app.snapshot) }
    }
  }

  /** Saves the buffer to the running entry if it differs from what the backend has. */
  async function commit() {
    const current = app.snapshot?.running
    if (!current) return
    const meta = $state.snapshot(timer.buffer)
    if (sameMeta(meta, metaOf(current))) return
    await act(() => api.updateRunningMeta(meta))
    // Show what the core made of it — a ticket split off the description,
    // for instance — also when the field still has the focus.
    const saved = app.snapshot?.running
    if (saved) {
      timer.buffer = metaOf(saved)
      timer.bufferId = saved.id
    }
  }

  function onTextKeyDown(event: KeyboardEvent) {
    if (event.key !== 'Enter' || event.isComposing) return
    event.preventDefault()
    void (running ? commit() : start())
  }

  function onTextBlur() {
    textFocused = false
    if (running) void commit()
  }

  // Pickers take effect at once.
  function pick(change: Partial<EntryMeta>) {
    edit(change)
    if (running) void commit()
  }
</script>

<!-- The two text fields have no border; a tint and the caret show the focus instead of a ring. -->
<div class="relative overflow-hidden rounded-card border border-hairline bg-surface">
  {#if running}
    <div class="absolute inset-y-0 left-0 w-[3px] bg-running" aria-hidden="true"></div>
  {/if}

  <div class="flex h-16 items-center gap-4 pr-3 pl-2">
    <input
      bind:this={descriptionInput}
      type="text"
      aria-label="Description"
      placeholder="What are you working on?"
      autocomplete="off"
      value={fields.description}
      oninput={(event) => edit({ description: event.currentTarget.value })}
      onkeydown={onTextKeyDown}
      onfocus={() => (textFocused = true)}
      onblur={onTextBlur}
      class="h-10 min-w-0 flex-1 rounded-control bg-transparent px-2.5 text-section text-fg transition-colors duration-[120ms] focus:bg-hover focus-visible:outline-none"
    />
    {#if running}
      <!-- Clicking the clock edits the running entry, for instance to move its start. -->
      <button
        type="button"
        title="Edit the running entry"
        onclick={() => openEditEntry(running.id)}
        class="-mx-2 rounded-control px-2 text-timer font-medium text-fg tabular-nums transition-colors duration-[120ms] hover:bg-hover"
      >
        <span class="sr-only">Elapsed time: </span>{formatHms(app.runningElapsed)}
      </button>
    {:else}
      <span class="text-timer font-medium text-fg-faint tabular-nums" aria-hidden="true">0:00:00</span>
    {/if}
    <!-- Same place and size whether it starts or stops. -->
    {#if running}
      <button
        type="button"
        aria-label="Stop timer"
        title="Stop timer"
        onclick={() => act(() => api.stopTimer())}
        class="flex size-10 shrink-0 items-center justify-center rounded-full bg-danger-fill text-on-accent transition-[background-color,filter] duration-[120ms] ease-out hover:bg-danger-fill-hover active:brightness-90"
      >
        <Icon icon={Square} class="fill-current" />
      </button>
    {:else}
      <button
        type="button"
        aria-label="Start timer"
        title="Start timer"
        onclick={start}
        class="flex size-10 shrink-0 items-center justify-center rounded-full bg-accent-fill text-on-accent transition-[background-color,filter] duration-[120ms] ease-out hover:bg-accent-fill-hover active:brightness-90"
      >
        <Icon icon={Play} size={18} class="translate-x-px fill-current" />
      </button>
    {/if}
  </div>

  <div class="flex h-11 items-center gap-1 border-t border-hairline pr-2 pl-2">
    <label
      class="flex h-7 w-[124px] shrink-0 items-center gap-1.5 rounded-control px-2 text-fg-muted transition-colors duration-[120ms] focus-within:bg-hover"
    >
      <Icon icon={Hash} size={14} />
      <input
        type="text"
        aria-label="Ticket"
        placeholder="Ticket"
        autocomplete="off"
        spellcheck="false"
        value={fields.ticket}
        oninput={(event) => edit({ ticket: event.currentTarget.value })}
        onkeydown={onTextKeyDown}
        onfocus={() => (textFocused = true)}
        onblur={onTextBlur}
        class="h-7 w-full min-w-0 bg-transparent text-body text-fg focus-visible:outline-none"
      />
    </label>
    <ProjectPicker
      tree={snapshot?.tree ?? []}
      value={fields.projectId}
      current={running?.project}
      onchange={(projectId) => pick({ projectId })}
    />
    <ActivityPicker
      activities={snapshot?.activities ?? []}
      value={fields.activityId}
      current={running?.activity}
      class="w-[160px] shrink"
      onchange={(activityId) => pick({ activityId })}
    />
    <div class="flex-1"></div>
    {#if running}
      <IconButton icon={X} label="Discard timer" onclick={() => (confirmDiscard = true)} />
    {/if}
  </div>
</div>

<ConfirmDialog
  bind:open={confirmDiscard}
  title="Discard this timer?"
  message="The time tracked so far will not be saved."
  confirmLabel="Discard"
  danger
  onconfirm={() => act(() => api.discardTimer())}
/>
