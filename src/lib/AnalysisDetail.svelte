<script lang="ts">
  import ItemIcon from "$lib/ItemIcon.svelte";
  import SkillOrder from "$lib/SkillOrder.svelte";
  import type { ChampionDetail, ItemPlan, Matchup, RankedItem, RunePage, RunePick, SkillPlan } from "$lib/build";
  import { flash } from "$lib/flash-key.svelte";
  import { chooseRune, type RuneColumn } from "$lib/rune-edit";
  import { orderedSpellIcons } from "$lib/spells";

  let {
    detail,
    loading,
    error,
    onRetry,
    laneTiers = {},
    selectable = false,
    spellIndex = $bindable(0),
    runeIndex = $bindable(0),
    onRuneChange,
  }: {
    detail: ChampionDetail | null;
    loading: boolean;
    error: string;
    onRetry: () => void;
    laneTiers?: Record<string, number>;
    selectable?: boolean;
    spellIndex?: number;
    runeIndex?: number;
    onRuneChange?: (index: number, page: RunePage) => void;
  } = $props();
  let tip = $state<{
    x: number;
    y: number;
    above: boolean;
    name: string;
    style: string;
    text: string;
    image: string;
  } | null>(null);

  const shownRune = $derived(detail?.runes[runeIndex] ?? null);
  let shownChampion = 0;

  $effect(() => {
    const id = detail?.champion.id ?? 0;
    if (id === shownChampion) {
      return;
    }
    shownChampion = id;
    runeIndex = 0;
    spellIndex = 0;
  });
  const favored = $derived(
    (detail?.matchups ?? [])
      .filter((row) => row.winRate >= 0.5)
      .sort((left, right) => right.winRate - left.winRate),
  );
  const unfavored = $derived(
    (detail?.matchups ?? [])
      .filter((row) => row.winRate < 0.5)
      .sort((left, right) => left.winRate - right.winRate),
  );

  function percent(rate: number): string {
    return `${(rate * 100).toFixed(2)}%`;
  }

  function games(count: number): string {
    return `${count.toLocaleString("ko-KR")}게임`;
  }

  function skillClass(letter: string): string {
    return letter.toLowerCase();
  }

  function pickRune(column: RuneColumn, rowIndex: number, id: number) {
    if (!selectable || !detail) {
      return;
    }
    const page = detail.runes[runeIndex];
    if (!page) {
      return;
    }
    const next = chooseRune(page, column, rowIndex, id);
    if (!next) {
      return;
    }
    if (onRuneChange) {
      onRuneChange(runeIndex, next);
    }
  }

  function showRuneTip(event: MouseEvent, pick: RunePick, style: string) {
    const rect = (event.currentTarget as HTMLElement).getBoundingClientRect();
    const above = window.innerHeight - rect.bottom < 180;
    let x = rect.left;
    if (x + 280 > window.innerWidth - 12) {
      x = Math.max(12, window.innerWidth - 292);
    }
    tip = {
      x,
      y: above ? rect.top - 8 : rect.bottom + 8,
      above,
      name: pick.name,
      style,
      text: pick.description,
      image: pick.imageUrl,
    };
  }
</script>

<section class="detail">
  {#if loading && !detail}
    <p class="note">상세를 불러오는 중</p>
  {:else if error && !detail}
    <p class="note">{error}</p>
    <button type="button" class="retry" onclick={onRetry}>다시 시도</button>
  {:else if detail}
    <h3>스펠</h3>
    <div class="spells">
      {#each detail.spells as spell, index (`${spell.spell1Id}-${spell.spell2Id}`)}
        {#if selectable}
          <button
            type="button"
            class="spell pickable"
            class:selected={spellIndex === index}
            aria-pressed={spellIndex === index}
            onclick={() => (spellIndex = index)}
          >
            {@render spellPair(spell)}
          </button>
        {:else}
          <div class="spell">
            {@render spellPair(spell)}
          </div>
        {/if}
      {/each}
    </div>

    {#if detail.skill}
      {@render skill(detail.skill)}
    {/if}

    {#if detail.runes.length > 0}
      <h3>룬</h3>
      <div class="choices">
        {#each detail.runes as rune, index (`${rune.primaryStyleId}-${rune.subStyleId}-${index}`)}
          <button
            type="button"
            class="choice"
            class:open={runeIndex === index}
            aria-pressed={runeIndex === index}
            onclick={() => (runeIndex = index)}
          >
            <span class="choice-icons">
              <img src={rune.primaryIcon} alt="" width="22" height="22" />
              <img src={rune.subIcon} alt="" width="22" height="22" />
            </span>
            <span class="pick">
              <strong>{percent(rune.pickRate)}</strong>
              <em>{games(rune.games)}</em>
            </span>
            <span class="win">{percent(rune.winRate)}</span>
          </button>
        {/each}
      </div>
      {#if shownRune}
        <div class="rune-board">
          <div class="rune-page">
            <div class="tree">
              <p><img src={shownRune.primaryIcon} alt="" width="16" height="16" />{shownRune.primaryName}</p>
              {#each shownRune.primaryRows as row, rowIndex (`primary-${rowIndex}`)}
                <div class="slot" class:wide={rowIndex === 0}>
                  {#each row as pick (`${pick.id}-${rowIndex}`)}
                    {@render runeButton(pick, "primary", rowIndex, shownRune.primaryName, rowIndex === 0 ? 32 : 26)}
                  {/each}
                </div>
              {/each}
            </div>
            <div class="tree">
              <p><img src={shownRune.subIcon} alt="" width="16" height="16" />{shownRune.subName}</p>
              {#if shownRune.primaryRows.length > shownRune.secondaryRows.length}
                <div class="slot wide"></div>
              {/if}
              {#each shownRune.secondaryRows as row, rowIndex (`secondary-${rowIndex}`)}
                <div class="slot">
                  {#each row as pick (`${pick.id}-${rowIndex}`)}
                    {@render runeButton(pick, "secondary", rowIndex, shownRune.subName, 26)}
                  {/each}
                </div>
              {/each}
            </div>
            <div class="tree">
              <p>파편</p>
              {#if shownRune.primaryRows.length > shownRune.shardRows.length}
                <div class="slot wide"></div>
              {/if}
              {#each shownRune.shardRows as row, rowIndex (`shard-${rowIndex}`)}
                <div class="slot">
                  {#each row as pick, pickIndex (`${pick.id}-${rowIndex}-${pickIndex}`)}
                    {@render runeButton(pick, "shard", rowIndex, "파편", 22)}
                  {/each}
                </div>
              {/each}
            </div>
          </div>
        </div>
      {/if}
    {/if}

    {#if detail.starters.length > 0}
      <h3>시작 아이템</h3>
      <div class="spells">
        {#each detail.starters as plan, index (index)}
          <div class="spell">
            <span class="icons">
              {#each plan.items as item, itemIndex (`${item.id}-${itemIndex}`)}
                <span class="stack">
                  <ItemIcon {item} size={32} />
                  {#if item.count > 1}
                    <em>×{item.count}</em>
                  {/if}
                </span>
              {/each}
            </span>
            <span class="pick">
              <strong>{percent(plan.pickRate)}</strong>
              <em>{games(plan.games)}</em>
            </span>
            <span class="win">{percent(plan.winRate)}</span>
          </div>
        {/each}
      </div>
    {/if}

    {#if detail.boots.length > 0}
      <h3>신발</h3>
      <div class="boots">
        {#each detail.boots as plan, index (index)}
          <div>
            {#if plan.items[0]}
              <ItemIcon item={plan.items[0]} size={32} />
            {/if}
            <strong class="win">{percent(plan.winRate)}</strong>
            <em>{games(plan.games)}</em>
          </div>
        {/each}
      </div>
    {/if}

    {#if detail.cores.length > 0 || detail.fourthItems.length > 0 || detail.fifthItems.length > 0}
      <div class="item-board">
        {#if detail.cores.length > 0}
          <section class="item-panel builds">
            <h3>추천 아이템 빌드</h3>
            <div class="rows">
              {#each detail.cores as plan, index (index)}
                {@render planRow(plan)}
              {/each}
            </div>
          </section>
        {/if}
        {@render slotColumn("네번째 아이템", detail.fourthItems)}
        {@render slotColumn("다섯번째 아이템", detail.fifthItems)}
      </div>
    {/if}

    {#if favored.length > 0 || unfavored.length > 0}
      <div class="matchup-board">
        {@render matchupColumn("유리한 챔피언", favored, true)}
        {@render matchupColumn("불리한 챔피언", unfavored, false)}
      </div>
    {/if}
  {/if}
  {#if tip}
    <div class="rune-tip" class:above={tip.above} style:left="{tip.x}px" style:top="{tip.y}px">
      <img src={tip.image} alt="" width="36" height="36" />
      <div>
        <strong>{tip.name}</strong>
        <em>{tip.style}</em>
        {#if tip.text}
          <p>{tip.text}</p>
        {/if}
      </div>
    </div>
  {/if}
</section>

{#snippet runeButton(pick: RunePick, column: RuneColumn, rowIndex: number, styleName: string, size: number)}
  {#if selectable}
    <button
      type="button"
      class="rune"
      class:chosen={pick.selected}
      aria-pressed={pick.selected}
      aria-label={pick.name}
      onclick={() => pickRune(column, rowIndex, pick.id)}
      onmouseenter={(event) => showRuneTip(event, pick, styleName)}
      onmouseleave={() => (tip = null)}
    >
      <img src={pick.imageUrl} alt="" width={size} height={size} />
    </button>
  {:else}
    <span
      class="rune"
      class:chosen={pick.selected}
      role="img"
      aria-label={pick.name}
      onmouseenter={(event) => showRuneTip(event, pick, styleName)}
      onmouseleave={() => (tip = null)}
    >
      <img src={pick.imageUrl} alt="" width={size} height={size} />
    </span>
  {/if}
{/snippet}

{#snippet spellPair(spell: ChampionDetail["spells"][number])}
  <span class="icons">
    {#each orderedSpellIcons(spell, flash.key) as icon (`${flash.key}-${icon.id}`)}
      <img src={icon.imageUrl} alt={icon.name} width="32" height="32" />
    {/each}
  </span>
  <span class="pick">
    <strong>{percent(spell.pickRate)}</strong>
    <em>{games(spell.games)}</em>
  </span>
  <span class="win">{percent(spell.winRate)}</span>
{/snippet}

{#snippet skill(plan: SkillPlan)}
  <h3>스킬</h3>
  <p class="priority">
    <SkillOrder priority={plan.priority} skills={plan.skills ?? []} />
    <em>픽 {percent(plan.pickRate)} · 승 {percent(plan.winRate)}</em>
  </p>
  <p class="order">
    {#each plan.order as letter, index (`order-${letter}-${index}`)}
      <span class="letter {skillClass(letter)}">{letter}</span>
    {/each}
  </p>
{/snippet}

{#snippet slotColumn(title: string, rows: RankedItem[])}
  {#if rows.length > 0}
    <section class="item-panel slots">
      <h3>{title}</h3>
      <div class="rows">
        {#each rows as row, index (`${title}-${row.item.id}-${index}`)}
          <div class="slot-line">
            <ItemIcon item={row.item} size={28} />
            <span class="slot-stats">
              <strong class="win">{percent(row.winRate)}</strong>
              <em>{games(row.games)}</em>
            </span>
          </div>
        {/each}
      </div>
    </section>
  {/if}
{/snippet}

{#snippet matchupColumn(title: string, rows: Matchup[], favoredSide: boolean)}
  <section class="matchup-panel">
    <h3>{title}</h3>
    <div class="faces">
      {#each rows as row (row.id)}
        <div class="face-card">
          <span class="portrait">
            <img src={row.imageUrl} alt="" width="46" height="46" />
            {#if laneTiers[row.name]}
              <i class="badge tier-{laneTiers[row.name]}">{laneTiers[row.name]}</i>
            {/if}
          </span>
          <span class="name">{row.name}</span>
          <strong class="rate" class:good={favoredSide} class:bad={!favoredSide}>{percent(row.winRate)}</strong>
          <em>{games(row.games)}</em>
        </div>
      {/each}
    </div>
  </section>
{/snippet}

{#snippet planRow(plan: ItemPlan)}
  <div class="row">
    <span class="icons">
      {#each plan.items as item, index (`${item.id}-${index}`)}
        {#if index > 0}<span class="chevron">›</span>{/if}
        <span class="stack">
          <ItemIcon {item} size={28} />
          {#if item.count > 1}
            <em>×{item.count}</em>
          {/if}
        </span>
      {/each}
    </span>
    <span class="slot-stats">
      <strong class="win">{percent(plan.winRate)}</strong>
      <em>{games(plan.games)} · 픽 {percent(plan.pickRate)}</em>
    </span>
  </div>
{/snippet}

<style>
  .detail {
    flex: 1;
    min-height: 0;
    overflow: auto;
    padding-bottom: 16px;
  }

  h3 {
    margin: 16px 0 8px;
    color: #8d98a8;
    font-size: 12px;
    font-weight: 650;
  }

  .rows {
    display: grid;
    gap: 8px;
  }

  .spells {
    display: flex;
    flex-wrap: nowrap;
    gap: 6px;
    align-items: center;
    padding: 10px 12px;
    border: 1px solid #2c3542;
    border-radius: 10px;
    background: #1d232d;
  }

  .spell {
    display: flex;
    flex: 1 1 0;
    align-items: center;
    justify-content: center;
    gap: 6px;
    min-width: 0;
  }

  .spell.pickable {
    border: 1px solid transparent;
    border-radius: 8px;
    padding: 4px 2px;
    background: transparent;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }

  .spell.pickable.selected {
    border-color: #6d5efc;
    background: #241f3d;
  }

  .pick {
    display: grid;
    justify-items: center;
    gap: 2px;
  }

  .pick strong {
    color: #f4f1ea;
    font-size: 15px;
    font-weight: 700;
  }

  .pick em {
    color: #8d98a8;
    font-size: 12px;
    font-style: normal;
    white-space: nowrap;
  }

  .spell .icons {
    flex: none;
    flex-wrap: nowrap;
  }

  .spell .pick strong,
  .spell .win {
    white-space: nowrap;
  }

  .win {
    color: #5383e8;
    font-size: 15px;
    font-weight: 700;
  }

  .item-board {
    display: flex;
    gap: 10px;
    align-items: flex-start;
    margin-top: 16px;
  }

  .item-panel {
    min-width: 0;
    padding: 10px 12px 6px;
    border: 1px solid #2c3542;
    border-radius: 10px;
    background: #1d232d;
  }

  .item-panel.builds {
    flex: 1.5;
  }

  .item-panel.slots {
    flex: 0.85;
  }

  .item-panel h3 {
    margin: 0 0 4px;
  }

  .item-panel .rows {
    gap: 0;
  }

  .row {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
    justify-content: space-between;
    padding: 7px 0;
    border-bottom: 1px solid #2c3542;
    color: #f4f1ea;
  }

  .item-panel .row:last-child,
  .slot-line:last-child {
    border-bottom: none;
  }

  .slot-line {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 7px 0;
    border-bottom: 1px solid #2c3542;
  }

  .slot-stats {
    display: grid;
    gap: 1px;
  }

  .row .slot-stats {
    justify-items: end;
    text-align: right;
  }

  .slot-stats em {
    color: #8d98a8;
    font-size: 12px;
    font-style: normal;
  }

  .slot-stats .win {
    font-size: 13px;
  }

  .choices {
    display: flex;
    gap: 8px;
  }

  .choice {
    flex: 1;
    min-width: 0;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
    padding: 10px 12px;
    border: 1px solid #2c3542;
    border-radius: 10px;
    background: #1d232d;
    color: #f4f1ea;
    font: inherit;
    cursor: pointer;
  }

  .choice.open {
    border-color: #5383e8;
    background: #1a2740;
  }

  .choice-icons {
    display: flex;
    flex: none;
    gap: 4px;
  }

  .choice-icons img {
    border-radius: 50%;
  }

  .choice .pick,
  .choice .win {
    flex: none;
    white-space: nowrap;
  }

  .rune-board {
    margin-top: 8px;
    padding: 14px 18px 16px;
    border: 1px solid #2c3542;
    border-radius: 10px;
    background: #1d232d;
  }

  .rune-page {
    display: flex;
    gap: 28px;
    align-items: flex-start;
  }

  .tree {
    display: grid;
    gap: 8px;
    justify-items: center;
  }

  .tree p {
    display: flex;
    align-items: center;
    gap: 6px;
    margin: 0;
    color: #f4f1ea;
    font-size: 13px;
  }

  .slot {
    display: flex;
    gap: 8px;
    align-items: center;
    justify-content: center;
    min-height: 26px;
  }

  .slot.wide {
    min-height: 32px;
  }

  .slot .rune {
    display: block;
    padding: 0;
    border: 0;
    border-radius: 50%;
    background: transparent;
  }

  .slot button.rune {
    cursor: pointer;
  }

  .slot .rune img {
    opacity: 0.4;
    border-radius: 50%;
  }

  .slot .rune.chosen img {
    opacity: 1;
    box-shadow: 0 0 0 2px #5383e8;
  }

  .slot .rune:hover img {
    opacity: 0.8;
  }

  .slot .rune.chosen:hover img {
    opacity: 1;
  }

  strong {
    font-size: 14px;
  }

  .row span,
  .priority em,
  .note,
  .icons,
  .perks,
  .shards,
  .priority,
  .order,
  .boots {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    align-items: center;
  }

  .priority,
  .order {
    margin: 0;
  }

  .order {
    margin-top: 8px;
  }

  img {
    display: block;
    border-radius: 6px;
    background: #11161d;
  }

  .stack {
    position: relative;
    display: inline-flex;
  }

  .stack em {
    position: absolute;
    right: -2px;
    bottom: -4px;
    padding: 0 3px;
    border-radius: 4px;
    background: #11161d;
    color: #f4f1ea;
    font-size: 10px;
    font-style: normal;
  }

  .letter {
    display: inline-grid;
    width: 18px;
    height: 18px;
    place-items: center;
    border-radius: 4px;
    color: white;
    font-size: 11px;
    font-weight: 700;
  }

  .q { background: #3d7ec2; }
  .w { background: #2f9e78; }
  .e { background: #c9922a; }
  .r { background: #8d4fd6; }

  .chevron {
    color: #8d98a8;
  }

  .boots {
    gap: 14px;
  }

  .boots div {
    display: grid;
    justify-items: center;
    gap: 2px;
  }

  .boots .win {
    font-size: 13px;
  }

  .boots em {
    color: #8d98a8;
    font-size: 12px;
    font-style: normal;
  }

  .matchup-board {
    display: flex;
    gap: 10px;
    align-items: flex-start;
    margin-top: 16px;
  }

  .matchup-panel {
    flex: 1;
    min-width: 0;
    padding: 10px 12px 14px;
    border: 1px solid #2c3542;
    border-radius: 10px;
    background: #1d232d;
  }

  .matchup-panel h3 {
    margin: 0 0 10px;
  }

  .faces {
    display: grid;
    grid-template-columns: repeat(auto-fill, minmax(74px, 1fr));
    gap: 12px 6px;
  }

  .face-card {
    display: grid;
    justify-items: center;
    min-width: 0;
    text-align: center;
  }

  .portrait {
    position: relative;
  }

  .portrait img {
    width: 46px;
    height: 46px;
    border-radius: 8px;
    object-fit: cover;
  }

  .badge {
    position: absolute;
    top: -4px;
    right: -6px;
    display: grid;
    width: 16px;
    height: 16px;
    place-items: center;
    border-radius: 4px;
    color: #fff;
    font-size: 10px;
    font-style: normal;
    font-weight: 700;
    background: #2c3542;
  }

  .badge.tier-1 { background: #0093ff; }
  .badge.tier-2 { background: #00bba3; }
  .badge.tier-3 { background: #ffb900; }
  .badge.tier-4 { background: #9aa4af; }
  .badge.tier-5 { background: #a88a67; }

  .face-card .name {
    max-width: 100%;
    margin-top: 4px;
    overflow: hidden;
    color: #f4f1ea;
    font-size: 11px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .face-card .rate {
    font-size: 12px;
    font-weight: 700;
  }

  .face-card .rate.good {
    color: #5383e8;
  }

  .face-card .rate.bad {
    color: #e84057;
  }

  .face-card em {
    color: #8d98a8;
    font-size: 11px;
    font-style: normal;
  }

  .note {
    margin: 8px 0;
  }

  .retry {
    padding: 8px 14px;
    border: 1px solid #2c3542;
    border-radius: 8px;
    background: #1d232d;
    color: #f4f1ea;
    font: inherit;
    cursor: pointer;
  }

  .rune-tip {
    position: fixed;
    z-index: 40;
    display: flex;
    gap: 10px;
    width: 280px;
    padding: 12px;
    border: 1px solid #3a4556;
    border-radius: 10px;
    background: #171c24;
    box-shadow: 0 12px 28px rgba(0, 0, 0, 0.45);
    pointer-events: none;
  }

  .rune-tip.above {
    transform: translateY(-100%);
  }

  .rune-tip img {
    flex: none;
    border-radius: 50%;
  }

  .rune-tip strong {
    display: block;
    color: #f4f1ea;
    font-size: 14px;
  }

  .rune-tip em {
    display: block;
    margin-top: 2px;
    color: #8d98a8;
    font-size: 12px;
    font-style: normal;
  }

  .rune-tip p {
    margin: 8px 0 0;
    color: #d5dbe3;
    font-size: 13px;
    line-height: 1.45;
    white-space: pre-line;
  }
</style>
