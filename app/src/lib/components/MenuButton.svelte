<script lang="ts" module>
  export interface MenuItem {
    label: string
    onselect: () => void
    /** Shown in the danger colour, below a separator. */
    danger?: boolean
  }
</script>

<script lang="ts">
  import Ellipsis from '@lucide/svelte/icons/ellipsis'
  import { tick } from 'svelte'
  import IconButton from './IconButton.svelte'
  import Popover from './Popover.svelte'

  type Props = {
    /** Accessible name of the button, e.g. `Actions for Webshop`. */
    label: string
    items: MenuItem[]
  }
  let { label, items }: Props = $props()

  let open = $state(false)
  let trigger = $state<HTMLButtonElement | null>(null)
  let menu = $state<HTMLDivElement>()

  const buttons = () => [...(menu?.querySelectorAll<HTMLButtonElement>('[role="menuitem"]') ?? [])]

  async function toggle() {
    open = !open
    if (!open) return
    await tick()
    buttons()[0]?.focus()
  }

  function select(item: MenuItem) {
    open = false
    trigger?.focus()
    item.onselect()
  }

  function onKeyDown(event: KeyboardEvent) {
    const all = buttons()
    const current = all.indexOf(document.activeElement as HTMLButtonElement)
    let next: number | null = null
    if (event.key === 'ArrowDown') next = (current + 1) % all.length
    else if (event.key === 'ArrowUp') next = (current - 1 + all.length) % all.length
    else if (event.key === 'Home') next = 0
    else if (event.key === 'End') next = all.length - 1
    else if (event.key === 'Tab') open = false
    if (next === null) return
    event.preventDefault()
    all[next]?.focus()
  }
</script>

<IconButton
  bind:ref={trigger}
  icon={Ellipsis}
  {label}
  aria-haspopup="menu"
  aria-expanded={open}
  onclick={toggle}
/>

<Popover bind:open anchor={trigger} align="end" role="menu" {label}>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div bind:this={menu} class="flex min-w-[168px] flex-col p-1" onkeydown={onKeyDown}>
    {#each items as item (item.label)}
      {#if item.danger}
        <div role="separator" class="mx-1 my-1 border-t border-hairline"></div>
      {/if}
      <button
        type="button"
        role="menuitem"
        onclick={() => select(item)}
        class={[
          'flex h-7 items-center rounded-control px-2 text-left whitespace-nowrap',
          'hover:bg-hover focus-visible:bg-accent-soft focus-visible:outline-none',
          item.danger ? 'text-danger' : 'text-fg',
        ]}
      >
        {item.label}
      </button>
    {/each}
  </div>
</Popover>
