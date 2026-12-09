<script lang="ts" module>
  export interface SelectOption {
    value: string
    label: string
  }
</script>

<script lang="ts">
  import ChevronDown from '@lucide/svelte/icons/chevron-down'
  import type { HTMLSelectAttributes } from 'svelte/elements'
  import Icon from './Icon.svelte'

  type Props = Omit<HTMLSelectAttributes, 'class' | 'value'> & {
    label?: string
    /** Accessible name when there is no visible label. */
    ariaLabel?: string
    value?: string
    options: SelectOption[]
    /** `ghost` has no border or background until hovered. */
    variant?: 'field' | 'ghost'
    /** Shown in muted text, for a "nothing chosen" option. */
    muted?: boolean
    compact?: boolean
    class?: string
    onchange?: (value: string) => void
  }
  let {
    label,
    ariaLabel,
    value = $bindable(''),
    options,
    variant = 'field',
    muted = false,
    compact = false,
    class: className,
    onchange,
    id,
    ...rest
  }: Props = $props()

  const uid = $props.id()
  const selectId = $derived(id ?? `${uid}-select`)
</script>

<div class={['flex min-w-0 flex-col gap-1', className]}>
  {#if label}
    <label for={selectId} class="text-small text-fg-muted">{label}</label>
  {/if}
  <div class="relative min-w-0">
    <!-- A native select: it opens the system menu. -->
    <select
      bind:value
      id={selectId}
      aria-label={label ? undefined : ariaLabel}
      onchange={(event) => onchange?.(event.currentTarget.value)}
      class={[
        'w-full min-w-0 appearance-none truncate rounded-control pr-7 pl-2.5 text-body',
        'transition-colors duration-[120ms] ease-out disabled:opacity-45',
        compact ? 'h-7' : 'h-8',
        muted ? 'text-fg-muted' : 'text-fg',
        variant === 'field'
          ? 'border border-strong bg-subtle'
          : 'bg-transparent hover:bg-hover active:bg-active',
      ]}
      {...rest}
    >
      {#each options as option (option.value)}
        <option value={option.value}>{option.label}</option>
      {/each}
    </select>
    <span class="pointer-events-none absolute inset-y-0 right-2 flex items-center text-fg-muted">
      <Icon icon={ChevronDown} size={14} />
    </span>
  </div>
</div>
