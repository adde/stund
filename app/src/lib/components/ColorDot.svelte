<script lang="ts">
  /** A small dot in a project's colour. Decorative: the project name is always next to it. */
  let { color, class: className }: { color: string; class?: string } = $props()
</script>

<span
  aria-hidden="true"
  class={['inline-block size-2 shrink-0 rounded-full', className]}
  style:background-color={color}
></span>
