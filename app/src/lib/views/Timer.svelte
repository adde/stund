<script lang="ts">
  import Plus from '@lucide/svelte/icons/plus'
  import Button from '../components/Button.svelte'
  import EntryList from '../components/EntryList.svelte'
  import StaleTimerBanner from '../components/StaleTimerBanner.svelte'
  import TimerCard from '../components/TimerCard.svelte'
  import View from '../components/View.svelte'
  import { openNewEntry } from '../state/entryDialog.svelte'
</script>

<View title="Timer">
  {#snippet actions()}
    <Button icon={Plus} onclick={openNewEntry}>Add entry</Button>
  {/snippet}

  <!-- The card stays put; the list scrolls beneath it. -->
  {#snippet pinned()}
    <div class="pt-1 pb-3">
      <TimerCard />
      <StaleTimerBanner />
    </div>
  {/snippet}

  <EntryList />
</View>
