<script lang="ts">
  import { regionIcons } from "$lib/region-icons";

  let { id }: { id: string } = $props();
</script>

<span class="mark">{@html regionIcons[id] ?? ""}</span>

<style>
  .mark {
    display: block;
    width: 18px;
    height: 18px;
    flex: none;
  }

  .mark :global(svg) {
    display: block;
    width: 18px;
    height: 18px;
  }
</style>
