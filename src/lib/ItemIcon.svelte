<script lang="ts">
  import type { ItemStack } from "$lib/build";

  let { item, size = 28 }: { item: ItemStack; size?: number } = $props();

  let tip = $state<{ x: number; y: number; above: boolean } | null>(null);

  function show(event: MouseEvent) {
    const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
    const above = window.innerHeight - rect.bottom < 220;
    let x = rect.left;
    if (x + 280 > window.innerWidth - 12) {
      x = Math.max(12, window.innerWidth - 292);
    }
    tip = { x, y: above ? rect.top - 8 : rect.bottom + 8, above };
  }
</script>

<img
  src={item.imageUrl}
  alt={item.name}
  width={size}
  height={size}
  onmouseenter={show}
  onmouseleave={() => (tip = null)}
/>
{#if tip}
  <div class="item-tip" class:above={tip.above} style:left="{tip.x}px" style:top="{tip.y}px">
    <header>
      <img src={item.imageUrl} alt="" width="36" height="36" />
      <div>
        <strong>{item.name}</strong>
        {#if item.gold > 0}
          <em>{item.gold.toLocaleString("ko-KR")} 골드</em>
        {/if}
      </div>
    </header>
    {#if (item.stats ?? []).length > 0}
      <ul>
        {#each item.stats as stat (`${stat.label}-${stat.value}`)}
          <li><span class="label">{stat.label}</span> <b>{stat.value}</b></li>
        {/each}
      </ul>
    {/if}
    {#if item.effect}
      <p>{@html item.effect}</p>
    {/if}
  </div>
{/if}

<style>
  img {
    display: block;
    border-radius: 6px;
    background: #11161d;
  }

  .item-tip {
    position: fixed;
    z-index: 40;
    width: 280px;
    padding: 12px;
    border: 1px solid #3a4556;
    border-radius: 10px;
    background: #171c24;
    box-shadow: 0 12px 28px rgba(0, 0, 0, 0.45);
    pointer-events: none;
  }

  .item-tip.above {
    transform: translateY(-100%);
  }

  header {
    display: flex;
    gap: 10px;
    align-items: center;
  }

  header img {
    flex: none;
  }

  strong {
    display: block;
    color: #f4f1ea;
    font-size: 14px;
  }

  em {
    display: block;
    margin-top: 2px;
    color: #ffb900;
    font-size: 12px;
    font-style: normal;
  }

  ul {
    margin: 10px 0 0;
    padding: 0;
    list-style: none;
  }

  li {
    color: #00cfbc;
    font-size: 13px;
    line-height: 1.45;
  }

  b {
    color: #fbbf24;
    font-weight: 650;
  }

  p {
    margin: 10px 0 0;
    color: #e5e7eb;
    font-size: 13px;
    line-height: 1.45;
    white-space: pre-line;
  }

  p :global(strong) {
    color: #ffffff;
    font-weight: 700;
  }

  p :global(.armor),
  p :global(.speed),
  p :global(.gold) {
    color: #f6ce4c;
  }

  p :global(.mr) {
    color: #84b0e1;
  }

  p :global(.health) {
    color: #00cfbc;
  }

  p :global(.mana) {
    color: #6aa6ff;
  }

  p :global(.physical) {
    color: #e85d5d;
  }

  p :global(.magic) {
    color: #9aa4ff;
  }

  p :global(.true),
  p :global(.shield) {
    color: #ffffff;
  }

  p :global(.keyword) {
    color: #f0e6d2;
  }

  p :global(.rules) {
    color: #8d98a8;
  }
</style>
