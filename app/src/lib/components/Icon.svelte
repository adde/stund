<script lang="ts">
  import type { LucideIcon } from '@lucide/svelte'

  type Props = {
    icon: LucideIcon
    size?: number
    /** Accessible name, for an icon that carries meaning without text. */
    label?: string
    class?: string
  }
  let { icon: Glyph, size = 16, label, class: className }: Props = $props()
</script>

<Glyph
  {size}
  strokeWidth={1.75}
  class={['shrink-0', className]}
  role={label ? 'img' : undefined}
  aria-label={label}
  aria-hidden={label ? undefined : 'true'}
/>
