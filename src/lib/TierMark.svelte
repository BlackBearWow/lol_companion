<script lang="ts">
  let { id }: { id: string } = $props();

  const files: Record<string, string> = {
    challenger: "challenger",
    grandmaster: "grandmaster",
    master_plus: "master",
    master: "master",
    diamond_plus: "diamond",
    diamond: "diamond",
    emerald_plus: "emerald",
    emerald: "emerald",
    platinum_plus: "platinum",
    platinum: "platinum",
    gold_plus: "gold",
    gold: "gold",
    silver: "silver",
    bronze: "bronze",
    iron: "iron",
  };

  const src = $derived(
    files[id]
      ? `https://opgg-static.akamaized.net/images/medals_mini/${files[id]}.png?image=q_auto:good,f_png,w_48`
      : "",
  );
</script>

{#if src}
  <img class="crest" {src} alt="" width="18" height="18" />
{/if}

<style>
  .crest {
    display: block;
    width: 18px;
    height: 18px;
    flex: none;
  }
</style>
