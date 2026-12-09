<script lang="ts">
  import { untrack } from 'svelte'
  import { api } from '../api'
  import Button from '../components/Button.svelte'
  import ColorSwatches from '../components/ColorSwatches.svelte'
  import Dialog from '../components/Dialog.svelte'
  import Select from '../components/Select.svelte'
  import TextField from '../components/TextField.svelte'
  import { isInlineError, mutate } from '../state/app.svelte'
  import type { Client, Project } from '../types'

  type Props = {
    project: Project
    /** The clients the project can belong to. */
    clients: Client[]
    colors: string[]
    onclose: () => void
  }
  let { project, clients, colors, onclose }: Props = $props()

  // The dialog is mounted for one project and edits a copy of its fields.
  const initial = untrack(() => project)
  let open = $state(true)
  let name = $state(initial.name)
  let clientId = $state(String(initial.clientId))
  let color = $state(initial.color)
  let error = $state<string | null>(null)
  let saving = $state(false)

  async function save() {
    if (saving) return
    saving = true
    error = null
    try {
      await mutate(() => api.updateProject(project.id, { clientId: Number(clientId), name, color }))
      open = false
    } catch (reason) {
      // Naming rules are the core's; its message goes under the field.
      if (isInlineError(reason)) error = reason.message
    } finally {
      saving = false
    }
  }

  function onKeyDown(event: KeyboardEvent) {
    if (event.key === 'Enter' && !event.isComposing && event.target instanceof HTMLInputElement) {
      event.preventDefault()
      void save()
    }
  }
</script>

<Dialog bind:open title="Edit project" width={380} {onclose} onkeydown={onKeyDown}>
  <!-- svelte-ignore a11y_autofocus -->
  <TextField label="Name" bind:value={name} {error} autofocus />
  <Select
    label="Client"
    bind:value={clientId}
    options={clients.map((client) => ({ value: String(client.id), label: client.name }))}
  />
  <div class="flex flex-col gap-2">
    <span class="text-small text-fg-muted">Colour</span>
    <ColorSwatches label="Colour" {colors} value={color} onchange={(next) => (color = next)} />
  </div>
  {#snippet footer()}
    <Button onclick={() => (open = false)}>Cancel</Button>
    <Button variant="primary" disabled={saving} onclick={save}>Save</Button>
  {/snippet}
</Dialog>
