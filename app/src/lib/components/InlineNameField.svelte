<script lang="ts">
  import { onMount } from 'svelte'

  type Props = {
    /** Accessible name, e.g. `Client name`. */
    label: string
    value: string
    placeholder?: string
    /** Shown beneath the input; the editor stays open with its text. */
    error?: string | null
    /** Text style of the input, to match what it replaces. */
    class?: string
    ref?: HTMLInputElement | null
    onsave: () => void
    oncancel: () => void
  }
  let {
    label,
    value = $bindable(),
    placeholder,
    error = null,
    class: className,
    ref: input = $bindable(null),
    onsave,
    oncancel,
  }: Props = $props()

  const messageId = $props.id()

  // The editor appears where the name is, focused, with the text selected.
  onMount(() => {
    input?.focus()
    input?.select()
  })

  function onKeyDown(event: KeyboardEvent) {
    if (event.isComposing) return
    if (event.key === 'Enter') {
      event.preventDefault()
      onsave()
    } else if (event.key === 'Escape') {
      event.preventDefault()
      event.stopPropagation()
      oncancel()
    }
  }
</script>

<div class="flex min-w-0 flex-1 flex-col gap-1">
  <input
    bind:this={input}
    bind:value
    type="text"
    aria-label={label}
    aria-invalid={error ? 'true' : undefined}
    aria-describedby={error ? messageId : undefined}
    {placeholder}
    autocomplete="off"
    spellcheck="false"
    onkeydown={onKeyDown}
    onblur={(event) => {
      // Leaving an empty editor cancels it; text is never thrown away
      // silently. Moving to another control of the same editor (marked with
      // `data-inline-editor`, like a colour button) is not leaving.
      const next = event.relatedTarget
      if (next instanceof Element && next.closest('[data-inline-editor]')) return
      if (value.trim() === '') oncancel()
    }}
    class={[
      'h-7 w-full min-w-0 rounded-control border bg-subtle px-2 text-fg',
      error ? 'border-danger' : 'border-strong',
      className,
    ]}
  />
  {#if error}
    <p id={messageId} class="text-small font-normal text-danger">{error}</p>
  {/if}
</div>
