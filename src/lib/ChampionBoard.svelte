<script lang="ts">
  import AnalysisDetail from "$lib/AnalysisDetail.svelte";
  import LaneTabs from "$lib/LaneTabs.svelte";
  import type { ChampionDetail, Matchup, RunePage } from "$lib/build";

  let {
    title,
    subject = "none",
    detail,
    laneTiers = {},
    laneChoices = [],
    laneId = "",
    onLane,
    counters,
    matchup,
    enemies = [],
    selectedEnemyId = 0,
    onEnemy,
    showRates = false,
    chooseEnemy = false,
    showCounters = false,
    counterLoading = false,
    counterError = "",
    counterLaneChoices = [],
    counterLaneId = "",
    onCounterLane,
    spellIndex = $bindable(0),
    runeIndex = $bindable(0),
    status,
    loading,
    error,
    onHover,
    onRetry,
    onRuneChange,
  }: {
    title: { name: string; imageUrl: string } | null;
    subject?: "me" | "opponent" | "none";
    detail: ChampionDetail | null;
    laneTiers?: Record<string, number>;
    laneChoices?: { id: string; label: string }[];
    laneId?: string;
    onLane?: (id: string) => void;
    counters: Matchup[];
    matchup: Matchup | null;
    enemies?: { id: number; name: string; imageUrl: string; winRate: number | null }[];
    selectedEnemyId?: number;
    onEnemy?: (id: number) => void;
    showRates?: boolean;
    chooseEnemy?: boolean;
    showCounters?: boolean;
    counterLoading?: boolean;
    counterError?: string;
    counterLaneChoices?: { id: string; label: string }[];
    counterLaneId?: string;
    onCounterLane?: (id: string) => void;
    spellIndex?: number;
    runeIndex?: number;
    status: string;
    loading: boolean;
    error: string;
    onHover: (id: number) => void;
    onRetry: () => void;
    onRuneChange?: (index: number, page: RunePage) => void;
  } = $props();

  function percent(rate: number): string {
    return `${(rate * 100).toFixed(2)}%`;
  }

  function games(count: number): string {
    return `${count.toLocaleString("ko-KR")}게임`;
  }
</script>

<section class="board">
  {#if title || enemies.length > 0}
    <div class="pick-head">
      {#if title}
        <header>
          <div class="title">
            {#if title.imageUrl}
              <img class="portrait" src={title.imageUrl} alt="" width="32" height="32" />
            {/if}
            <h2>{title.name}</h2>
          </div>
          {#if laneChoices.length > 0}
            <LaneTabs lanes={laneChoices} selected={laneId} onSelect={(id) => onLane?.(id)} />
          {/if}
        </header>
      {/if}
      {#if enemies.length > 0}
        <div class="enemies" role="group" aria-label="상대 챔피언">
          {#each enemies as enemy (enemy.id)}
            {#if chooseEnemy}
              <button
                type="button"
                class="enemy"
                class:on={enemy.id === selectedEnemyId}
                aria-pressed={enemy.id === selectedEnemyId}
                onclick={() => onEnemy?.(enemy.id)}
              >
                {@render enemyFace(enemy)}
              </button>
            {:else}
              <div class="enemy">
                {@render enemyFace(enemy)}
              </div>
            {/if}
          {/each}
        </div>
      {/if}
    </div>
  {/if}

  {#if matchup}
    <p class="matchup">{matchup.name} 상대 승률 {percent(matchup.winRate)} · {games(matchup.games)}</p>
  {/if}

  {#if status}
    <p class="note">{status}</p>
  {/if}

  {#if showCounters}
    <div class="counter-head">
      <h3>이 상대에게 강한 챔피언</h3>
      {#if counterLaneChoices.length > 0}
        <LaneTabs lanes={counterLaneChoices} selected={counterLaneId} onSelect={(id) => onCounterLane?.(id)} />
      {/if}
    </div>
    {#if counterLoading}
      <p class="note">카운터를 불러오는 중</p>
    {:else if counterError}
      <p class="note">{counterError}</p>
      <button type="button" class="retry" onclick={onRetry}>다시 시도</button>
    {:else if counters.length > 0}
      <div class="counters">
        {#each counters as counter (counter.id)}
          <button
            type="button"
            class="counter"
            title="{counter.name} {percent(counter.winRate)} {games(counter.games)}"
            onclick={() => onHover(counter.id)}
          >
            <img src={counter.imageUrl} alt="" width="28" height="28" />
            <span class="counter-copy">
              <span class="counter-name">{counter.name}</span>
              <span class="counter-rate">{percent(counter.winRate)}</span>
            </span>
          </button>
        {/each}
      </div>
    {:else}
      <p class="note">표시할 카운터가 없습니다.</p>
    {/if}
  {/if}

  {#if loading && !detail}
    <p class="note">상세를 불러오는 중</p>
  {:else if error && !detail}
    <p class="note">{error}</p>
    <button type="button" class="retry" onclick={onRetry}>다시 시도</button>
  {:else if detail}
    <AnalysisDetail
      {detail}
      {laneTiers}
      selectable
      bind:spellIndex
      bind:runeIndex
      {onRuneChange}
      loading={false}
      error=""
      onRetry={() => {}}
    />
  {:else if !showCounters && subject === "me"}
    <p class="note">상세를 불러오는 중</p>
  {:else if !showCounters && subject !== "opponent"}
    <p class="note">챔피언을 고르면 상세가 나옵니다.</p>
  {/if}

  <p class="source">OP.GG</p>
</section>

{#snippet enemyFace(enemy: { name: string; imageUrl: string; winRate: number | null })}
  {#if enemy.imageUrl}
    <img src={enemy.imageUrl} alt="" width="32" height="32" />
  {/if}
  <span class="enemy-copy">
    <span class="enemy-name">{enemy.name}</span>
    {#if showRates}
      <span
        class="enemy-rate"
        class:high={enemy.winRate != null && enemy.winRate >= 0.5}
        class:low={enemy.winRate != null && enemy.winRate < 0.5}
      >
        {enemy.winRate == null ? "" : percent(enemy.winRate)}
      </span>
    {/if}
  </span>
{/snippet}

<style>
  .board {
    color: #f4f1ea;
  }

  .pick-head {
    position: sticky;
    top: 0;
    z-index: 2;
    margin-bottom: 12px;
    padding-bottom: 10px;
    background: #14181f;
  }

  header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 16px;
  }

  .enemies {
    display: grid;
    grid-template-columns: repeat(5, minmax(0, 1fr));
    gap: 8px;
    margin-top: 10px;
  }

  .enemy {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    padding: 6px 8px;
    border: 1px solid #2c3542;
    border-radius: 10px;
    background: #1d232d;
    color: inherit;
    font: inherit;
    text-align: left;
  }

  button.enemy {
    cursor: pointer;
  }

  .enemy.on {
    border-color: #c8aa6e;
  }

  .enemy img {
    width: 32px;
    height: 32px;
    flex: none;
    border-radius: 8px;
    background: #11161d;
  }

  .enemy-copy {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .enemy-name,
  .enemy-rate {
    overflow: hidden;
    font-size: 12px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .enemy-name {
    color: #f4f1ea;
  }

  .enemy-rate {
    min-height: 16px;
    color: #8d98a8;
    font-weight: 650;
  }

  .enemy-rate.high {
    color: #7dcea0;
  }

  .enemy-rate.low {
    color: #e08b8b;
  }

  .title {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }

  .portrait {
    width: 32px;
    height: 32px;
    flex: none;
    border-radius: 8px;
    object-fit: cover;
    background: #11161d;
  }

  h2 {
    margin: 0;
    overflow: hidden;
    font-size: 26px;
    font-weight: 650;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  h3,
  .source {
    margin: 0;
    color: #8d98a8;
    font-size: 12px;
  }

  .note {
    color: #b7c0cc;
    font-size: 13px;
  }

  .matchup,
  .note,
  .source {
    margin: 12px 0 0;
  }

  .matchup {
    color: #c8aa6e;
    font-weight: 650;
  }

  h3 {
    margin: 16px 0 8px;
  }

  .counter-head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    margin: 8px 0;
  }

  .counter-head h3 {
    margin: 0;
  }

  .counter,
  .retry {
    border: 1px solid #2c3542;
    background: #1d232d;
    color: inherit;
    font: inherit;
    cursor: pointer;
  }

  .counter img {
    display: block;
    width: 28px;
    height: 28px;
    flex: none;
    border-radius: 6px;
    background: #11161d;
  }

  .retry {
    margin-top: 14px;
    padding: 10px 12px;
    border: 0;
    border-radius: 10px;
    background: #6d5efc;
    color: white;
    font-weight: 650;
  }

  .counters {
    display: grid;
    grid-template-columns: repeat(8, minmax(0, 1fr));
    gap: 6px;
  }

  .counter {
    display: flex;
    align-items: center;
    gap: 6px;
    min-width: 0;
    padding: 4px 6px;
    border-radius: 8px;
    text-align: left;
  }

  .counter-copy {
    display: flex;
    flex-direction: column;
    min-width: 0;
  }

  .counter-name,
  .counter-rate {
    max-width: 100%;
    overflow: hidden;
    color: #f4f1ea;
    font-size: 12px;
    line-height: 1.2;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .counter-rate {
    color: #7dcea0;
    font-weight: 650;
  }

  .source {
    margin-bottom: 8px;
  }

  @media (max-width: 720px) {
    .counters {
      grid-template-columns: repeat(4, minmax(0, 1fr));
    }
  }
</style>
