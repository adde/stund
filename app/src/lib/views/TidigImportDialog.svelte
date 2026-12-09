<script lang="ts">
  import { api } from '../api'
  import Button from '../components/Button.svelte'
  import Dialog from '../components/Dialog.svelte'
  import { errorMessage, isInlineError, mutate, toast } from '../state/app.svelte'
  import { changeCount, importedMessage, summaryLines } from '../tidigText'
  import type { TidigImport } from '../types'

  type Props = { open: boolean }
  let { open = $bindable() }: Props = $props()

  // The dialog has no logic of its own. It holds the pasted text; the backend
  // reads it and says what an import would do.
  let text = $state('')
  let report = $state<TidigImport | null>(null)
  let error = $state<string | null>(null)
  let importing = $state(false)
  // The newest preview that was asked for; answers to older ones are dropped.
  let latest = 0
  let timer: ReturnType<typeof setTimeout> | undefined

  const uid = $props.id()
  const inputId = `${uid}-input`
  const messageId = `${uid}-message`
  const changes = $derived(report ? changeCount(report) : 0)

  function changed() {
    const request = ++latest
    const pasted = text
    clearTimeout(timer)
    if (pasted.trim() === '') {
      report = null
      error = null
      return
    }
    // A short pause, so that typing does not ask for a preview per key.
    timer = setTimeout(() => void preview(pasted, request), 150)
  }

  async function preview(pasted: string, request: number) {
    try {
      const result = await api.tidigPreview(pasted)
      if (request !== latest) return
      report = result
      error = null
    } catch (reason) {
      if (request !== latest) return
      report = null
      error = errorMessage(reason)
    }
  }

  async function run() {
    if (importing || changes === 0) return
    importing = true
    try {
      const done = await mutate(() => api.tidigImport(text))
      toast(importedMessage(done))
      open = false
    } catch (reason) {
      // Anything else was shown as a toast by `mutate`.
      if (isInlineError(reason)) error = reason.message
    } finally {
      importing = false
    }
  }

  function closed() {
    latest += 1
    clearTimeout(timer)
    text = ''
    report = null
    error = null
  }
</script>

<Dialog bind:open title="Import from Tidig" width={520} onclose={closed}>
  <p class="text-small text-fg-muted">
    Paste the JSON that Tidig's web page loads: the list of customers and activities, or the
    projects of one customer. New names are added and changed names are updated. Nothing is
    deleted.
  </p>

  <div class="flex flex-col gap-1">
    <label for={inputId} class="text-small text-fg-muted">JSON from Tidig</label>
    <textarea
      id={inputId}
      bind:value={text}
      oninput={changed}
      rows="5"
      autocomplete="off"
      spellcheck="false"
      placeholder={'{ "customers": [ … ] }'}
      aria-invalid={error ? 'true' : undefined}
      aria-describedby={error ? messageId : undefined}
      class={[
        'w-full resize-none rounded-control border bg-subtle px-2.5 py-1.5 text-small text-fg',
        'transition-colors duration-[120ms] ease-out',
        error ? 'border-danger' : 'border-strong',
      ]}
    ></textarea>
    {#if error}
      <p id={messageId} class="text-small text-danger">{error}</p>
    {/if}
  </div>

  <div class="flex flex-col gap-3" aria-live="polite">
    {#if report}
      <ul class="flex flex-col gap-0.5">
        {#each summaryLines(report) as line (line)}
          <li>{line}</li>
        {/each}
        {#if changes === 0}
          <li class="text-fg-muted">There is nothing new to import.</li>
        {/if}
      </ul>

      {#if changes > 0}
        <ul
          aria-label="Changes"
          class="max-h-[168px] overflow-y-auto rounded-card border border-hairline"
        >
          {#each report.newClients as name (name)}
            {@render row('Client', name)}
          {/each}
          {#each report.renamedClients as { from, to } (to)}
            {@render row('Client', to, `was ${from}`)}
          {/each}
          {#each report.newProjects as { client, name } (`${client}/${name}`)}
            {@render row('Project', name, client)}
          {/each}
          {#each report.renamedProjects as { from, to } (to)}
            {@render row('Project', to, `was ${from}`)}
          {/each}
          {#each report.newActivities as name (name)}
            {@render row('Activity', name)}
          {/each}
          {#each report.renamedActivities as { from, to } (to)}
            {@render row('Activity', to, `was ${from}`)}
          {/each}
        </ul>
      {/if}

      {#if report.skipped.length > 0}
        <div class="rounded-card border border-warning-border bg-warning-soft px-3 py-2">
          <p class="font-medium">Not imported</p>
          <ul class="mt-1 flex max-h-[96px] flex-col gap-1 overflow-y-auto">
            {#each report.skipped as { name, reason }, index (index)}
              <li class="text-small">
                {name || 'No name'} <span class="text-fg-muted">— {reason}</span>
              </li>
            {/each}
          </ul>
        </div>
      {/if}

      {#if report.missingClients.length + report.missingProjects.length > 0}
        <div class="text-small text-fg-muted">
          <p>Imported earlier and no longer in Tidig's list. They are left as they are:</p>
          <p class="mt-0.5 text-fg">
            {[
              ...report.missingClients,
              ...report.missingProjects.map(({ client, name }) => `${client} / ${name}`),
            ].join(', ')}
          </p>
        </div>
      {/if}
    {/if}
  </div>

  {#snippet footer()}
    <Button onclick={() => (open = false)}>Cancel</Button>
    <Button variant="primary" disabled={changes === 0 || importing} onclick={run}>Import</Button>
  {/snippet}
</Dialog>

{#snippet row(kind: string, name: string, detail?: string)}
  <li class="flex min-h-7 items-center gap-2.5 border-b border-hairline px-3 py-1 last:border-b-0">
    <span class="w-[52px] shrink-0 text-small text-fg-muted">{kind}</span>
    <span class="min-w-0 truncate" title={name}>{name}</span>
    {#if detail}
      <span class="min-w-0 shrink truncate text-fg-muted" title={detail}>{detail}</span>
    {/if}
  </li>
{/snippet}
