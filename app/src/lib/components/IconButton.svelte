<script lang="ts">
  import type { LucideIcon } from '@lucide/svelte'
  import type { HTMLButtonAttributes } from 'svelte/elements'
  import Icon from './Icon.svelte'

  type Props = Omit<HTMLButtonAttributes, 'class' | 'aria-label' | 'title' | 'children'> & {
    icon: LucideIcon
    /** Accessible name, also shown as the tooltip. */
    label: string
    size?: 'compact' | 'default'
    tone?: 'default' | 'danger'
    class?: string
    ref?: HTMLButtonElement | null
  }
  let {
    icon,
    label,
    size = 'default',
    tone = 'default',
    class: className,
    ref = $bindable(null),
    type = 'button',
    ...rest
  }: Props = $props()
</script>

<button
  bind:this={ref}
  {type}
  aria-label={label}
  title={label}
  class={[
    'inline-flex shrink-0 items-center justify-center rounded-control',
    'transition-colors duration-[120ms] ease-out hover:bg-hover active:bg-active',
    'disabled:pointer-events-none disabled:opacity-45',
    size === 'compact' ? 'size-6' : 'size-7',
    tone === 'danger' ? 'text-danger' : 'text-fg-muted hover:text-fg',
    className,
  ]}
  {...rest}
>
  <Icon {icon} />
</button>
