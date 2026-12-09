<script lang="ts">
  import type { Snippet } from 'svelte'
  import { popoverOpened } from './overlay'

  type Props = {
    open: boolean
    /** The trigger the panel hangs under. It gets the focus back on Escape. */
    anchor: HTMLElement | null | undefined
    /** Width in px; the content's width when left out. */
    width?: number
    maxHeight?: number
    /** Which edge of the anchor the panel lines up with. */
    align?: 'start' | 'end'
    role?: 'dialog' | 'menu' | 'listbox'
    label?: string
    children: Snippet
    onclose?: () => void
  }
  let {
    open = $bindable(),
    anchor,
    width,
    maxHeight,
    align = 'start',
    role = 'dialog',
    label,
    children,
    onclose,
  }: Props = $props()

  const GAP = 4
  const MARGIN = 8

  let panel = $state<HTMLDivElement>()
  let position = $state<{ left: number; top: number } | null>(null)

  // Fixed positioning, so that a scrolling list or a dialog cannot clip the
  // panel. Until it has been placed the panel is transparent rather than
  // hidden, because a hidden element cannot take the focus.
  function place() {
    if (!anchor || !panel) return
    const a = anchor.getBoundingClientRect()
    const p = panel.getBoundingClientRect()
    const preferred = align === 'end' ? a.right - p.width : a.left
    const left = Math.max(MARGIN, Math.min(preferred, window.innerWidth - p.width - MARGIN))
    const below = a.bottom + GAP
    const above = a.top - GAP - p.height
    const fitsBelow = below + p.height <= window.innerHeight - MARGIN
    position = { left, top: fitsBelow || above < MARGIN ? below : above }
  }

  function close(returnFocus: boolean) {
    open = false
    onclose?.()
    if (returnFocus) anchor?.focus()
  }

  $effect(() => {
    if (!open || !panel) return
    const closed = popoverOpened()
    place()

    const onPointerDown = (event: PointerEvent) => {
      const target = event.target
      if (target instanceof Node && (panel?.contains(target) || anchor?.contains(target))) return
      close(false)
    }
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key !== 'Escape') return
      event.preventDefault()
      event.stopPropagation()
      close(true)
    }
    const resized = new ResizeObserver(place)
    resized.observe(panel)

    document.addEventListener('pointerdown', onPointerDown, true)
    document.addEventListener('keydown', onKeyDown, true)
    window.addEventListener('resize', place)
    window.addEventListener('scroll', place, true)
    return () => {
      closed()
      position = null
      resized.disconnect()
      document.removeEventListener('pointerdown', onPointerDown, true)
      document.removeEventListener('keydown', onKeyDown, true)
      window.removeEventListener('resize', place)
      window.removeEventListener('scroll', place, true)
    }
  })
</script>

{#if open}
  <div
    bind:this={panel}
    {role}
    aria-label={label}
    style:left="{position?.left ?? 0}px"
    style:top="{position?.top ?? 0}px"
    style:width={width ? `${width}px` : undefined}
    style:max-height={maxHeight ? `${maxHeight}px` : undefined}
    style:opacity={position ? undefined : '0'}
    class="fixed z-50 flex flex-col overflow-hidden rounded-card bg-surface text-fg shadow-popover"
  >
    {@render children()}
  </div>
{/if}
