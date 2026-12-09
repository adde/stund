<script lang="ts">
  import type { Snippet } from 'svelte'

  type Props = {
    variant?: 'neutral' | 'warning' | 'accent'
    class?: string
    children: Snippet
  }
  let { variant = 'neutral', class: className, children }: Props = $props()

  const variants = {
    neutral: 'bg-active text-fg-muted',
    warning: 'bg-warning-soft text-warning',
    accent: 'bg-accent-soft text-accent-text',
  }
</script>

<span
  class={[
    'inline-flex h-[18px] shrink-0 items-center rounded-full px-2 text-caption font-medium whitespace-nowrap',
    variants[variant],
    className,
  ]}
>
  {@render children()}
</span>
