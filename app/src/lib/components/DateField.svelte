<script lang="ts">
  import type { HTMLInputAttributes } from 'svelte/elements'

  type Props = Omit<HTMLInputAttributes, 'class' | 'value' | 'type' | 'onchange'> & {
    label?: string
    /** Accessible name when there is no visible label. */
    ariaLabel?: string
    /** `YYYY-MM-DD`, or empty. */
    value?: string
    error?: string | null
    /** Marks the field invalid when the message is shown elsewhere. */
    invalid?: boolean
    class?: string
    onchange?: (value: string) => void
  }
  let {
    label,
    ariaLabel,
    value = $bindable(''),
    error = null,
    invalid = false,
    class: className,
    onchange,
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
  <!-- A native date input: it brings the system's date picker. -->
  <input
    bind:value
    id={inputId}
    type="date"
    aria-label={label ? undefined : ariaLabel}
    aria-invalid={error || invalid ? 'true' : undefined}
    aria-describedby={error ? messageId : undefined}
    onchange={(event) => onchange?.(event.currentTarget.value)}
    class={[
      'h-8 w-full min-w-0 rounded-control border bg-subtle px-2.5 text-body text-fg tabular-nums',
      'transition-colors duration-[120ms] ease-out disabled:opacity-45',
      error || invalid ? 'border-danger' : 'border-strong',
    ]}
    {...rest}
  />
  {#if error}
    <p id={messageId} class="text-small text-danger">{error}</p>
  {/if}
</div>
