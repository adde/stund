<script lang="ts">
  import Clock from '@lucide/svelte/icons/clock'
  import EmptyState from '../components/EmptyState.svelte'
  import View from '../components/View.svelte'
</script>

<View title="Timer">
  <EmptyState icon={Clock} title="Timer" detail="This view is built in a later step." />
</View>
