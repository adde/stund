<script lang="ts">
  import type { HTMLInputAttributes } from 'svelte/elements'

  type Props = Omit<HTMLInputAttributes, 'class' | 'value' | 'type'> & {
    label?: string
    value?: string
    /** Shown beneath the input in muted text. */
    hint?: string
    /** Shown beneath the input instead of the hint, and marks the input invalid. */
    error?: string | null
    compact?: boolean
    class?: string
    ref?: HTMLInputElement | null
  }
  let {
    label,
    value = $bindable(''),
    hint,
    error = null,
    compact = false,
    class: className,
    ref = $bindable(null),
    id,
    ...rest
  }: Props = $props()

  const uid = $props.id()
  const inputId = $derived(id ?? `${uid}-input`)
  const messageId = `${uid}-message`
</script>

<div class={['flex min-w-0 flex-col gap-1', className]}>
  {#if label}
    <label for={inputId} class="text-small text-fg-muted">{label}</label>
  {/if}
  <input
    bind:this={ref}
    bind:value
    id={inputId}
    type="text"
    autocomplete="off"
    spellcheck="false"
    aria-invalid={error ? 'true' : undefined}
    aria-describedby={error || hint ? messageId : undefined}
    class={[
      'w-full min-w-0 rounded-control border bg-subtle px-2.5 text-body text-fg',
      'transition-colors duration-[120ms] ease-out disabled:opacity-45',
      compact ? 'h-7' : 'h-8',
      error ? 'border-danger' : 'border-strong',
    ]}
    {...rest}
  />
  {#if error}
    <p id={messageId} class="text-small text-danger">{error}</p>
  {:else if hint}
    <p id={messageId} class="text-small text-fg-muted">{hint}</p>
  {/if}
</div>
