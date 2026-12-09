<script lang="ts">
  import type { LucideIcon } from '@lucide/svelte'
  import type { Snippet } from 'svelte'
  import type { HTMLButtonAttributes } from 'svelte/elements'
  import Icon from './Icon.svelte'

  type Props = Omit<HTMLButtonAttributes, 'class'> & {
    variant?: 'primary' | 'secondary' | 'ghost' | 'danger' | 'ghost-danger'
    size?: 'compact' | 'default'
    /** Leading icon. */
    icon?: LucideIcon
    class?: string
    ref?: HTMLButtonElement | null
    children?: Snippet
  }
  let {
    variant = 'secondary',
    size = 'default',
    icon,
    class: className,
    ref = $bindable(null),
    type = 'button',
    children,
    ...rest
  }: Props = $props()

  const variants = {
    primary: 'bg-accent-fill text-on-accent hover:bg-accent-fill-hover active:brightness-90',
    secondary: 'border border-hairline bg-subtle text-fg hover:bg-active active:brightness-95',
    ghost: 'text-fg hover:bg-hover active:bg-active',
    danger: 'bg-danger-fill text-on-accent hover:bg-danger-fill-hover active:brightness-90',
    'ghost-danger': 'text-danger hover:bg-hover active:bg-active',
  }
  const sizes = {
    compact: 'h-7 gap-1 px-2.5 text-small',
    default: 'h-8 gap-1.5 px-3 text-body',
  }
</script>

<button
  bind:this={ref}
  {type}
  class={[
    'inline-flex shrink-0 items-center justify-center rounded-control font-medium whitespace-nowrap',
    'transition-[background-color,filter] duration-[120ms] ease-out',
    'disabled:pointer-events-none disabled:opacity-45',
    variants[variant],
    sizes[size],
    className,
  ]}
  {...rest}
>
  {#if icon}<Icon {icon} />{/if}
  {@render children?.()}
</button>
