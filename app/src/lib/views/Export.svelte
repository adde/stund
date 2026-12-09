<script lang="ts">
  import Download from '@lucide/svelte/icons/download'
  import EmptyState from '../components/EmptyState.svelte'
  import View from '../components/View.svelte'
</script>

<View title="Export">
  <EmptyState icon={Download} title="Export" detail="This view is built in a later step." />
</View>
