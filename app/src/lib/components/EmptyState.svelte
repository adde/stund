<script lang="ts">
  import type { LucideIcon } from '@lucide/svelte'
  import type { Snippet } from 'svelte'
  import Icon from './Icon.svelte'

  type Props = {
    icon: LucideIcon
    title: string
    detail?: string
    /** An optional button. */
    children?: Snippet
  }
  let { icon, title, detail, children }: Props = $props()
</script>

<div class="flex flex-col items-center gap-1 px-6 py-16 text-center">
  <Icon {icon} size={28} class="mb-2 text-fg-faint" />
  <p class="font-medium text-fg">{title}</p>
  {#if detail}
    <p class="text-fg-muted">{detail}</p>
  {/if}
  {#if children}
    <div class="mt-3">{@render children()}</div>
  {/if}
</div>
