<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { tick } from "svelte";
  import AnalysisDetail from "$lib/AnalysisDetail.svelte";
  import LaneTabs from "$lib/LaneTabs.svelte";
  import type { ChampionDetail } from "$lib/build";
  import { filters, rememberFilters } from "$lib/filters.svelte";
  import RegionMark from "$lib/RegionMark.svelte";
  import TierMark from "$lib/TierMark.svelte";

  type GameLength = {
    minutes: number;
    winRate: number;
  };

  type ChampionRow = {
    key: string;
    name: string;
    imageUrl: string;
    winRate: number;
    pickRate: number;
    banRate: number;
    tier: number;
    rank: number;
    gameLengths: GameLength[];
    lengthsLoaded?: boolean;
  };

  type ChampionGameLengths = {
    key: string;
    gameLengths: GameLength[];
  };

  type LaneChampions = {
    id: string;
    champions: ChampionRow[];
  };

  type ChampionAnalysis = {
    region: string;
    tier: string;
    patch: string;
    patches: string[];
    lanes: LaneChampions[];
  };

  const regions = [
    { id: "kr", label: "한국" },
    { id: "na", label: "북미" },
    { id: "euw", label: "서유럽" },
    { id: "eune", label: "동유럽" },
    { id: "jp", label: "일본" },
    { id: "oce", label: "오세아니아" },
    { id: "br", label: "브라질" },
    { id: "las", label: "라남" },
    { id: "lan", label: "라북" },
    { id: "me", label: "중동" },
    { id: "tr", label: "튀르키예" },
    { id: "ru", label: "러시아" },
    { id: "sea", label: "동남아" },
    { id: "tw", label: "대만" },
    { id: "vn", label: "베트남" },
    { id: "global", label: "전체 서버" },
  ];

  const tiers = [
    { id: "all", label: "전체 티어" },
    { id: "challenger", label: "챌린저" },
    { id: "grandmaster", label: "그랜드마스터" },
    { id: "master_plus", label: "마스터+" },
    { id: "master", label: "마스터" },
    { id: "diamond_plus", label: "다이아+" },
    { id: "diamond", label: "다이아" },
    { id: "emerald_plus", label: "에메랄드+" },
    { id: "emerald", label: "에메랄드" },
    { id: "platinum_plus", label: "플래티넘+" },
    { id: "platinum", label: "플래티넘" },
    { id: "gold_plus", label: "골드+" },
    { id: "gold", label: "골드" },
    { id: "silver", label: "실버" },
    { id: "bronze", label: "브론즈" },
    { id: "iron", label: "아이언" },
  ];

  const laneTabs = [
    { id: "top", label: "탑" },
    { id: "jungle", label: "정글" },
    { id: "mid", label: "미드" },
    { id: "adc", label: "원딜" },
    { id: "support", label: "서포터" },
  ] as const;

  let analysis = $state<ChampionAnalysis | null>(null);
  let analysisError = $state("");
  let loading = $state(true);
  let lane = $state("top");
  let region = $state(filters.region);
  let tier = $state(filters.tier);
  let patch = $state(filters.patch);
  let patches = $state<string[]>([]);
  let requestId = 0;
  let loadStarted = false;
  let lengthTip = $state<{ x: number; y: number; label: string; winRate: number } | null>(null);
  let openMenu = $state<"region" | "tier" | null>(null);
  let regionRoot = $state<HTMLDivElement | null>(null);
  let tierRoot = $state<HTMLDivElement | null>(null);
  let tableWrap = $state<HTMLDivElement | null>(null);
  let selected = $state<{ key: string; name: string; imageUrl: string } | null>(null);
  let detail = $state<ChampionDetail | null>(null);
  let detailError = $state("");
  let detailLoading = $state(false);
  let detailKey = "";
  let detailReload = $state(0);
  let listScroll = 0;
  const lengthState = new Map<string, "loading" | "done">();
  const regionLabel = $derived(regions.find((item) => item.id === region)?.label ?? "한국");
  const tierLabel = $derived(tiers.find((item) => item.id === tier)?.label ?? "골드+");

  const rows = $derived(analysis?.lanes.find((item) => item.id === lane)?.champions ?? []);

  function inShell(): boolean {
    return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
  }

  function openDetail(row: ChampionRow) {
    openMenu = null;
    listScroll = tableWrap?.scrollTop ?? 0;
    selected = { key: row.key, name: row.name, imageUrl: row.imageUrl };
  }

  async function closeDetail() {
    selected = null;
    detail = null;
    detailError = "";
    detailKey = "";
    await tick();
    if (tableWrap) {
      tableWrap.scrollTop = listScroll;
    }
  }

  function percent(rate: number): string {
    return `${(rate * 100).toFixed(2)}%`;
  }

  function bucketLabel(points: GameLength[], index: number): string {
    const minutes = points[index]?.minutes ?? 0;
    const next = points[index + 1]?.minutes;
    if (next === undefined) {
      return `${minutes}분 이상`;
    }
    if (index === 0) {
      return `${next}분 미만`;
    }
    return `${minutes}–${next}분`;
  }

  function barHeight(rate: number): string {
    const scaled = (rate - 0.45) / 0.12;
    return `${Math.round(Math.min(1, Math.max(0.16, scaled)) * 100)}%`;
  }

  function showLength(event: MouseEvent | FocusEvent, points: GameLength[], index: number) {
    const bar = event.currentTarget as HTMLElement;
    const rect = bar.getBoundingClientRect();
    lengthTip = {
      x: rect.left + rect.width / 2,
      y: rect.top,
      label: bucketLabel(points, index),
      winRate: points[index]?.winRate ?? 0,
    };
  }

  function hideLength(event: MouseEvent) {
    const next = event.relatedTarget;
    if (next instanceof HTMLElement && next.classList.contains("bar")) {
      return;
    }
    lengthTip = null;
  }

  async function fillLengths(
    nextRegion: string,
    nextTier: string,
    nextPatch: string,
    position: string,
    champions: string[],
    cacheId: string,
  ) {
    try {
      const result = await invoke<ChampionGameLengths[]>("lane_game_lengths", {
        region: nextRegion,
        tier: nextTier,
        patch: nextPatch,
        position,
        champions,
      });
      if (
        !analysis ||
        analysis.region !== nextRegion ||
        analysis.tier !== nextTier ||
        analysis.patch !== nextPatch
      ) {
        lengthState.delete(cacheId);
        return;
      }
      if (!result.some((item) => item.gameLengths.length > 0)) {
        lengthState.delete(cacheId);
        return;
      }
      const byKey = new Map(result.map((item) => [item.key, item.gameLengths]));
      analysis = {
        ...analysis,
        lanes: analysis.lanes.map((lane) => {
          if (lane.id !== position) {
            return lane;
          }
          return {
            ...lane,
            champions: lane.champions.map((row) => {
              if (!byKey.has(row.key)) {
                return row;
              }
              return {
                ...row,
                gameLengths: byKey.get(row.key) ?? [],
                lengthsLoaded: true,
              };
            }),
          };
        }),
      };
      lengthState.delete(cacheId);
    } catch {
      lengthState.delete(cacheId);
    }
  }

  async function loadAnalysis(nextRegion: string, nextTier: string, nextPatch: string) {
    const id = ++requestId;
    loading = true;
    analysisError = "";
    try {
      const result = await invoke<ChampionAnalysis>("ranked_champion_analysis", {
        region: nextRegion,
        tier: nextTier,
        patch: nextPatch,
      });
      if (id !== requestId) {
        return;
      }
      analysis = result;
      patches = result.patches.length > 0 ? result.patches : result.patch ? [result.patch] : [];
      region = result.region;
      tier = result.tier;
      patch = result.patch;
      keepFilters();
    } catch {
      if (id !== requestId) {
        return;
      }
      analysisError = "챔피언 분석을 불러오지 못했습니다.";
    } finally {
      if (id === requestId) {
        loading = false;
      }
    }
  }

  function toggleMenu(menu: "region" | "tier") {
    openMenu = openMenu === menu ? null : menu;
  }

  function keepFilters() {
    filters.region = region;
    filters.tier = tier;
    filters.patch = patch;
    rememberFilters();
  }

  function chooseRegion(value: string) {
    openMenu = null;
    if (value === region) {
      return;
    }
    region = value;
    keepFilters();
    loadAnalysis(value, tier, patch);
  }

  function chooseTier(value: string) {
    openMenu = null;
    if (value === tier) {
      return;
    }
    tier = value;
    keepFilters();
    loadAnalysis(region, value, patch);
  }

  function choosePatch(event: Event) {
    const value = (event.currentTarget as HTMLSelectElement).value;
    if (!value || value === patch) {
      return;
    }
    patch = value;
    keepFilters();
    loadAnalysis(region, tier, value);
  }

  $effect(() => {
    const current = analysis;
    const position = lane;
    if (!current || loading) {
      return;
    }
    const selected = current.lanes.find((item) => item.id === position);
    if (!selected || selected.champions.length === 0) {
      return;
    }
    const cacheId = `${current.region}|${current.tier}|${current.patch}|${position}`;
    const champions = selected.champions
      .filter((row) => row.key && !row.lengthsLoaded)
      .map((row) => row.key);
    if (champions.length === 0 || lengthState.get(cacheId) === "loading") {
      return;
    }
    lengthState.set(cacheId, "loading");
    void fillLengths(current.region, current.tier, current.patch, position, champions, cacheId);
  });

  $effect(() => {
    const current = selected;
    const position = lane;
    const nextRegion = region;
    const nextTier = tier;
    const nextPatch = patch;
    const reload = detailReload;
    if (!current) {
      return;
    }
    if (!inShell()) {
      detail = null;
      detailLoading = false;
      detailError = "상세를 불러오지 못했습니다.";
      return;
    }
    const key = `${reload}|${nextRegion}|${nextTier}|${nextPatch}|${position}|${current.key}`;
    if (key === detailKey) {
      return;
    }
    detailKey = key;
    detail = null;
    detailLoading = true;
    detailError = "";
    void invoke<ChampionDetail>("champion_detail", {
      region: nextRegion,
      tier: nextTier,
      patch: nextPatch,
      championKey: current.key,
      position,
    })
      .then((value) => {
        if (detailKey !== key) {
          return;
        }
        detail = value;
        detailLoading = false;
      })
      .catch((reason) => {
        if (detailKey !== key) {
          return;
        }
        detail = null;
        detailError = typeof reason === "string" && reason.trim() ? reason : "상세를 불러오지 못했습니다.";
        detailLoading = false;
      });
  });

  $effect(() => {
    if (!selected) {
      return;
    }
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape" && !openMenu) {
        void closeDetail();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  });

  $effect(() => {
    if (loadStarted) {
      return;
    }
    loadStarted = true;
    void loadAnalysis(region, tier, patch);
  });

  $effect(() => {
    if (!openMenu) {
      return;
    }
    const root = openMenu === "region" ? regionRoot : tierRoot;
    const onPointer = (event: PointerEvent) => {
      if (!root?.contains(event.target as Node)) {
        openMenu = null;
      }
    };
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        openMenu = null;
      }
    };
    window.addEventListener("pointerdown", onPointer);
    window.addEventListener("keydown", onKey);
    return () => {
      window.removeEventListener("pointerdown", onPointer);
      window.removeEventListener("keydown", onKey);
    };
  });
</script>

<main>
  <header>
    {#if selected}
      <div class="title">
        <button type="button" class="back" aria-label="챔피언 목록" onclick={closeDetail}>‹</button>
        {#if selected.imageUrl}
          <img class="portrait" src={selected.imageUrl} alt="" width="32" height="32" />
        {/if}
        <h1>{selected.name}</h1>
      </div>
    {:else}
      <h1>개인/2인 랭크</h1>
    {/if}
    <div class="toolbar">
    <LaneTabs lanes={laneTabs} selected={lane} onSelect={(id) => (lane = id)} />
    <div class="pick" bind:this={regionRoot}>
      <button
        type="button"
        class="menu-button"
        aria-label="서버"
        aria-haspopup="listbox"
        aria-expanded={openMenu === "region"}
        onclick={() => toggleMenu("region")}
      >
        <RegionMark id={region} />
        <span>{regionLabel}</span>
        <svg class="chevron" viewBox="0 0 12 12" aria-hidden="true">
          <path fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" d="M2.5 4.5 6 8l3.5-3.5" />
        </svg>
      </button>
      {#if openMenu === "region"}
        <div class="menu-panel" role="listbox" aria-label="서버">
          {#each regions as item (item.id)}
            <button
              type="button"
              role="option"
              aria-selected={region === item.id}
              class:selected={region === item.id}
              onclick={() => chooseRegion(item.id)}
            >
              <RegionMark id={item.id} />
              <span>{item.label}</span>
            </button>
          {/each}
        </div>
      {/if}
    </div>
    <div class="pick" bind:this={tierRoot}>
      <button
        type="button"
        class="menu-button"
        aria-label="티어"
        aria-haspopup="listbox"
        aria-expanded={openMenu === "tier"}
        onclick={() => toggleMenu("tier")}
      >
        <TierMark id={tier} />
        <span>{tierLabel}</span>
        <svg class="chevron" viewBox="0 0 12 12" aria-hidden="true">
          <path fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" d="M2.5 4.5 6 8l3.5-3.5" />
        </svg>
      </button>
      {#if openMenu === "tier"}
        <div class="menu-panel" role="listbox" aria-label="티어">
          {#each tiers as item (item.id)}
            <button
              type="button"
              role="option"
              aria-selected={tier === item.id}
              class:selected={tier === item.id}
              onclick={() => chooseTier(item.id)}
            >
              <TierMark id={item.id} />
              <span>{item.label}</span>
            </button>
          {/each}
        </div>
      {/if}
    </div>
    <label class="pick">
      <svg class="pick-icon" viewBox="0 0 24 24" aria-hidden="true">
        <circle cx="12" cy="12" r="8" fill="none" stroke="currentColor" stroke-width="1.7" />
        <path fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" d="M12 8v4.5l3 2" />
      </svg>
      {#if patches.length === 0}
        <select aria-label="패치" disabled>
          <option value="">{loading ? "불러오는 중" : "패치 없음"}</option>
        </select>
      {:else}
        <select aria-label="패치" value={patch} onchange={choosePatch}>
          {#each patches as item (item)}
            <option value={item}>{item}</option>
          {/each}
        </select>
      {/if}
    </label>
    <p class="source">OP.GG</p>
    </div>
  </header>

  {#if selected}
    <AnalysisDetail
      {detail}
      loading={detailLoading}
      error={detailError}
      laneTiers={Object.fromEntries(rows.map((row) => [row.name, row.tier]))}
      onRetry={() => (detailReload += 1)}
    />
  {:else if loading}
    <p class="status">챔피언 분석을 불러오는 중입니다.</p>
  {:else if analysisError}
    <p class="status">{analysisError}</p>
    <button type="button" class="retry" onclick={() => loadAnalysis(region, tier, patch)}>다시 시도</button>
  {:else if rows.length === 0}
    <p class="status">이 라인의 챔피언 분석이 없습니다.</p>
  {:else}
    <div class="table-wrap" bind:this={tableWrap}>
      <table>
        <thead>
          <tr>
            <th>티어</th>
            <th>챔피언</th>
            <th class="lengths">구간별 승률</th>
            <th>승률</th>
            <th>픽률</th>
            <th>밴률</th>
          </tr>
        </thead>
        <tbody>
          {#each rows as row (`${row.rank}-${row.name}`)}
            <tr class="clickable" tabindex="0" onclick={() => openDetail(row)} onkeydown={(event) => { if (event.key === "Enter") openDetail(row); }}>
              <td><span class="tier tier-{row.tier}">{row.tier}</span></td>
              <td class="name">
                <span class="champion">
                  {#if row.imageUrl}
                    <img src={row.imageUrl} alt="" width="36" height="36" />
                  {/if}
                  {row.name}
                </span>
              </td>
              <td class="lengths">
                {#if row.gameLengths.length > 0}
                  <div class="bars">
                    {#each row.gameLengths as point, index (`${point.minutes}`)}
                      <button
                        type="button"
                        class="bar"
                        class:above={point.winRate >= 0.5}
                        style:height={barHeight(point.winRate)}
                        aria-label="{bucketLabel(row.gameLengths, index)} 승률 {percent(point.winRate)}"
                        onclick={(event) => event.stopPropagation()}
                        onmouseenter={(event) => showLength(event, row.gameLengths, index)}
                        onfocus={(event) => showLength(event, row.gameLengths, index)}
                        onmouseleave={hideLength}
                        onblur={() => (lengthTip = null)}
                      ></button>
                    {/each}
                  </div>
                {/if}
              </td>
              <td>{percent(row.winRate)}</td>
              <td>{percent(row.pickRate)}</td>
              <td>{percent(row.banRate)}</td>
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {/if}
  {#if lengthTip}
    <div class="length-tip" style:left="{lengthTip.x}px" style:top="{lengthTip.y}px">
      <strong>{lengthTip.label}</strong>
      <span class:above={lengthTip.winRate >= 0.5}>승률: {percent(lengthTip.winRate)}</span>
    </div>
  {/if}
</main>

<style>
  main {
    min-height: 0;
    flex: 1;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    color: #f4f1ea;
  }

  header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 16px;
    margin-bottom: 12px;
  }

  .title {
    display: flex;
    align-items: center;
    gap: 8px;
    flex: none;
  }

  .back {
    width: 32px;
    height: 32px;
    flex: none;
    border: 1px solid #2c3542;
    border-radius: 8px;
    background: #1d232d;
    color: #f4f1ea;
    font-size: 22px;
    line-height: 1;
    cursor: pointer;
  }

  .portrait {
    width: 32px;
    height: 32px;
    flex: none;
    border-radius: 8px;
    object-fit: cover;
    background: #11161d;
  }

  h1 {
    margin: 0;
    font-size: 26px;
    font-weight: 650;
    white-space: nowrap;
  }

  .source {
    margin: 0;
    color: #8d98a8;
    font-size: 13px;
    white-space: nowrap;
  }

  .toolbar {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-left: auto;
    flex: none;
  }

  .pick {
    position: relative;
    display: flex;
    align-items: center;
    flex: 0 1 auto;
    min-width: 0;
  }

  .menu-button {
    display: flex;
    align-items: center;
    gap: 8px;
    height: 36px;
    padding: 0 10px 0 8px;
    border: 1px solid #2c3542;
    border-radius: 10px;
    background: #1d232d;
    color: #f4f1ea;
    font: inherit;
    font-size: 13px;
    white-space: nowrap;
    cursor: pointer;
  }

  .chevron {
    width: 12px;
    height: 12px;
    color: #9aa4af;
  }

  .menu-panel {
    position: absolute;
    top: calc(100% + 6px);
    left: 0;
    z-index: 30;
    width: max-content;
    min-width: max(100%, 172px);
    max-height: 320px;
    overflow-x: hidden;
    overflow-y: auto;
    padding: 4px;
    border: 1px solid #2c3542;
    border-radius: 10px;
    background: #1d232d;
    box-shadow: 0 12px 28px rgba(0, 0, 0, 0.45);
  }

  .menu-panel button {
    display: flex;
    align-items: center;
    gap: 8px;
    box-sizing: border-box;
    width: 100%;
    padding: 7px 12px 7px 8px;
    border: 0;
    border-radius: 7px;
    background: transparent;
    color: #f4f1ea;
    font: inherit;
    font-size: 13px;
    text-align: left;
    white-space: nowrap;
    cursor: pointer;
  }

  .menu-panel button:hover,
  .menu-panel button.selected {
    background: #2a3340;
  }

  .pick-icon {
    position: absolute;
    left: 10px;
    width: 16px;
    height: 16px;
    color: #9aa4af;
    pointer-events: none;
  }

  .pick select {
    height: 36px;
    width: auto;
    max-width: 148px;
    border: 1px solid #2c3542;
    border-radius: 10px;
    background: #1d232d;
    color: #f4f1ea;
    font: inherit;
    font-size: 13px;
    padding: 0 26px 0 32px;
  }

  .pick select:disabled {
    color: #8d98a8;
  }

  .retry {
    border: 1px solid #2c3542;
    border-radius: 8px;
    background: #1d232d;
    color: #f4f1ea;
    font: inherit;
    cursor: pointer;
  }

  .status {
    margin: 8px 0;
    color: #b7c0cc;
  }

  .retry {
    width: fit-content;
    padding: 8px 14px;
  }

  .table-wrap {
    flex: 1;
    min-height: 0;
    overflow: auto;
  }

  table {
    width: 100%;
    border-collapse: collapse;
    font-size: 14px;
  }

  th {
    position: sticky;
    top: 0;
    padding: 8px 10px;
    background: #1d232d;
    color: #8d98a8;
    font-weight: 600;
    text-align: right;
    white-space: nowrap;
  }

  th:nth-child(2),
  td.name {
    text-align: left;
  }

  tr.clickable {
    cursor: pointer;
  }

  tr.clickable:hover td,
  tr.clickable:focus-visible td {
    background: #222a36;
  }

  td {
    padding: 9px 10px;
    border-top: 1px solid #2c3542;
    text-align: right;
    font-variant-numeric: tabular-nums;
  }

  .name {
    font-weight: 650;
  }

  .champion {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .champion img {
    width: 36px;
    height: 36px;
    border-radius: 8px;
    object-fit: cover;
  }

  .tier {
    display: inline-grid;
    place-items: center;
    width: 1.6em;
    height: 1.6em;
    border-radius: 4px;
    background: #2c3542;
    color: #fff;
    font-weight: 700;
  }

  .tier-1 {
    background: #0093ff;
  }

  .tier-2 {
    background: #00bba3;
  }

  .tier-3 {
    background: #ffb900;
  }

  .tier-4 {
    background: #9aa4af;
  }

  th.lengths,
  td.lengths {
    text-align: center;
  }

  .bars {
    display: flex;
    align-items: flex-end;
    justify-content: center;
    gap: 3px;
    height: 28px;
    margin: 0 auto;
  }

  .bar {
    display: block;
    width: 5px;
    min-height: 0;
    padding: 0;
    border: 0;
    border-radius: 1px;
    background: #c23650;
    cursor: default;
  }

  .bar.above {
    background: #038f0c;
  }

  .length-tip {
    position: fixed;
    z-index: 20;
    transform: translate(-50%, calc(-100% - 10px));
    padding: 8px 10px;
    border-radius: 8px;
    background: #0c0e12;
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.45);
    pointer-events: none;
    text-align: left;
    white-space: nowrap;
  }

  .length-tip strong {
    display: block;
    color: #f4f1ea;
    font-size: 13px;
    font-weight: 700;
  }

  .length-tip span {
    display: block;
    margin-top: 2px;
    color: #ff5b71;
    font-size: 12px;
  }

  .length-tip span.above {
    color: #3ddc84;
  }

  .tier-5 {
    background: #a88a67;
  }
</style>
