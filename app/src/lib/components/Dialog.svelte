<script lang="ts">
  import type { Snippet } from 'svelte'
  import { isPopoverOpen } from './overlay'

  type Props = {
    open: boolean
    title: string
    /** Width in px. */
    width?: number
    children: Snippet
    /** Buttons, right-aligned; put the primary one last. */
    footer?: Snippet
    /** Called whenever the dialog has closed, for any reason. */
    onclose?: () => void
    onkeydown?: (event: KeyboardEvent) => void
  }
  let { open = $bindable(), title, width = 420, children, footer, onclose, onkeydown }: Props =
    $props()

  let element = $state<HTMLDialogElement>()
  const titleId = $props.id()

  // The native <dialog> brings the focus trap, Escape, and focus returning to
  // whatever opened it.
  $effect(() => {
    if (!element) return
    if (open && !element.open) element.showModal()
    else if (!open && element.open) element.close()
  })

  function handleClose() {
    open = false
    onclose?.()
  }

  function handleCancel(event: Event) {
    // Escape belongs to the popover inside the dialog, if one is open.
    if (isPopoverOpen()) event.preventDefault()
  }
</script>

<dialog
  bind:this={element}
  aria-labelledby={titleId}
  onclose={handleClose}
  oncancel={handleCancel}
  {onkeydown}
  style:width="{width}px"
  class="m-auto max-h-[calc(100vh-48px)] max-w-[calc(100vw-48px)] overflow-y-auto rounded-dialog border border-hairline bg-surface text-fg shadow-dialog open:animate-appear"
>
  <div class="flex flex-col gap-4 p-5">
    <h2 id={titleId} class="text-section font-semibold">{title}</h2>
    {@render children()}
    {#if footer}
      <div class="flex items-center justify-end gap-2 pt-1">
        {@render footer()}
      </div>
    {/if}
  </div>
</dialog>
