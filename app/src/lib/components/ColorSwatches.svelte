<script lang="ts">
  type Props = {
    /** Accessible name of the group. */
    label: string
    /** The palette, as `#RRGGBB`. */
    colors: string[]
    value: string | null
    onchange: (color: string) => void
  }
  let { label, colors, value, onchange }: Props = $props()

  let group = $state<HTMLDivElement>()
  const selected = $derived(colors.findIndex((color) => color.toUpperCase() === value?.toUpperCase()))

  function choose(index: number, focus = false) {
    const color = colors[index]
    if (!color) return
    onchange(color)
    if (focus) queueMicrotask(() => group?.querySelectorAll<HTMLElement>('[role="radio"]')[index]?.focus())
  }

  function onKeyDown(event: KeyboardEvent) {
    const step =
      event.key === 'ArrowRight' || event.key === 'ArrowDown'
        ? 1
        : event.key === 'ArrowLeft' || event.key === 'ArrowUp'
          ? -1
          : 0
    if (step === 0 || colors.length === 0) return
    event.preventDefault()
    choose((Math.max(selected, 0) + step + colors.length) % colors.length, true)
  }
</script>

<!-- The palette as a radio group: one tab stop, arrow keys move the selection. -->
<div
  bind:this={group}
  role="radiogroup"
  aria-label={label}
  tabindex="-1"
  onkeydown={onKeyDown}
  class="flex flex-wrap gap-2"
>
  {#each colors as color, index (color)}
    {@const checked = index === selected}
    <button
      type="button"
      role="radio"
      aria-checked={checked}
      aria-label="Colour {index + 1} of {colors.length}"
      tabindex={checked || (selected === -1 && index === 0) ? 0 : -1}
      onclick={() => choose(index)}
      class={[
        'size-5 rounded-full transition-shadow duration-[120ms]',
        checked && 'shadow-[0_0_0_2px_var(--bg-surface),0_0_0_4px_var(--fg)]',
      ]}
      style:background-color={color}
    ></button>
  {/each}
</div>
