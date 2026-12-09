<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { onMount } from "svelte";
  import type { ChampionBuild, ChampionDetail, RunePage } from "$lib/build";
  import { keepsPick, showsChampionBoard } from "$lib/champ-phase";
  import ChampionBoard from "$lib/ChampionBoard.svelte";
  import { filters } from "$lib/filters.svelte";
  import { flash } from "$lib/flash-key.svelte";
  import { withRunePage } from "$lib/rune-edit";
  import { spellSlots } from "$lib/spells";

  type Phase = "waitingForClient" | "connected" | "inChampSelect" | "inGame";

  type ChampionView = {
    id: number;
    name: string;
    locked: boolean;
  };

  type ChampSelectSnapshot = {
    phase: Phase;
    note: string;
    lane: { id: string; label: string } | null;
    me: ChampionView | null;
    opponent: ChampionView | null;
    enemies: ChampionView[];
  };

  const waiting: ChampSelectSnapshot = {
    phase: "waitingForClient",
    note: "게임을 수락하면 픽이 여기에 나옵니다.",
    lane: null,
    me: null,
    opponent: null,
    enemies: [],
  };

  let snapshot = $state<ChampSelectSnapshot>(waiting);
  let build = $state<ChampionBuild | null>(null);
  let detail = $state<ChampionDetail | null>(null);
  let analysis = $state<{
    lanes: { id: string; champions: { name: string; imageUrl: string; tier: number; pickRate: number }[] }[];
  } | null>(null);
  let buildLoading = $state(false);
  let detailLoading = $state(false);
  let buildError = $state("");
  let detailError = $state("");
  let selectedSpell = $state(0);
  let selectedRune = $state(0);
  let pickedLane = $state("");
  let selectedEnemyId = $state(0);
  let counterLane = $state("");
  let applying = $state(false);
  let status = $state("");
  let reload = $state(0);
  let loadedKey = "";
  let detailKey = "";
  let analysisKey = "";
  let seenChampion = -1;
  let appliedKey = "";

  function inShell(): boolean {
    return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
  }

  function message(reason: unknown, fallback: string): string {
    return typeof reason === "string" && reason.trim() ? reason : fallback;
  }

  onMount(() => {
    if (!inShell()) {
      return;
    }

    let sawEvent = false;
    let stop = () => {};
    listen<ChampSelectSnapshot>("champ-select", (event) => {
      sawEvent = true;
      snapshot = event.payload;
    }).then(async (unlisten) => {
      stop = unlisten;
      if (sawEvent) {
        return;
      }
      const value = await invoke<ChampSelectSnapshot>("champ_select_snapshot").catch(() => null);
      if (!sawEvent && value) {
        snapshot = value;
      }
    });
    return () => stop();
  });

  $effect(() => {
    const id = snapshot.me?.id ?? 0;
    if (id === seenChampion) {
      return;
    }
    seenChampion = id;
    selectedSpell = 0;
    selectedRune = 0;
    pickedLane = "";
    status = "";
    appliedKey = "";
  });

  const enemies = $derived(snapshot.enemies ?? []);

  $effect(() => {
    const ids = enemies.map((enemy) => enemy.id);
    if (!ids.includes(selectedEnemyId)) {
      selectedEnemyId = ids[0] ?? 0;
      counterLane = "";
    }
  });

  const laneTabs = [
    { id: "top", label: "탑" },
    { id: "jungle", label: "정글" },
    { id: "mid", label: "미드" },
    { id: "adc", label: "원딜" },
    { id: "support", label: "서포터" },
  ];

  function analysisLane(id: string): string {
    if (id === "middle") return "mid";
    if (id === "bottom") return "adc";
    if (id === "utility") return "support";
    return id;
  }

  function bestLane(name: string): string {
    let best = "";
    let rate = -1;
    for (const lane of analysis?.lanes ?? []) {
      const row = lane.champions.find((champion) => champion.name === name);
      if (row && row.pickRate > rate) {
        rate = row.pickRate;
        best = lane.id;
      }
    }
    return best;
  }

  const position = $derived.by(() => {
    if (pickedLane) {
      return pickedLane;
    }
    if (snapshot.lane) {
      return analysisLane(snapshot.lane.id);
    }
    const name = snapshot.me?.name ?? snapshot.opponent?.name ?? "";
    if (!name) {
      return "";
    }
    return bestLane(name) || (analysis ? "top" : "");
  });

  const selectedEnemy = $derived(enemies.find((enemy) => enemy.id === selectedEnemyId) ?? null);
  const counterPosition = $derived.by(() => {
    if (counterLane) {
      return counterLane;
    }
    const name = selectedEnemy?.name ?? "";
    if (!name) {
      return "";
    }
    return bestLane(name) || (analysis ? "top" : "");
  });

  $effect(() => {
    const token = reload;
    const region = filters.region;
    const tier = filters.tier;
    const patch = filters.patch;
    const phase = snapshot.phase;
    const live = keepsPick(phase);
    const championId = snapshot.me?.id ?? 0;
    const lane = position;
    if (!inShell() || !live || !championId) {
      detailKey = "";
      detail = null;
      detailLoading = false;
      if (!live) {
        detailError = "";
      }
      return;
    }
    if (!lane) {
      detailKey = "";
      detail = null;
      detailLoading = true;
      detailError = "";
      return;
    }
    const key = `${token}|${region}|${tier}|${patch}|${lane}|${championId}`;
    if (key === detailKey) {
      return;
    }
    detailKey = key;
    detailLoading = true;
    detailError = "";
    detail = null;
    void invoke<ChampionDetail>("champion_detail_by_id", {
      region,
      tier,
      patch,
      championId,
      position: lane,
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
        detailError = message(reason, "상세를 불러오지 못했습니다.");
        detailLoading = false;
      });
  });

  $effect(() => {
    const token = reload;
    const region = filters.region;
    const tier = filters.tier;
    const patch = filters.patch;
    const phase = snapshot.phase;
    const live = keepsPick(phase);
    const championId = snapshot.me?.locked ? 0 : selectedEnemyId;
    const lane = counterPosition;
    if (!inShell() || !live || !championId || !lane) {
      loadedKey = "";
      build = null;
      buildLoading = false;
      if (!live) {
        buildError = "";
      }
      return;
    }
    const key = `${token}|${region}|${tier}|${patch}|${lane}|${championId}`;
    if (key === loadedKey) {
      return;
    }
    loadedKey = key;
    buildLoading = true;
    buildError = "";
    build = null;
    void invoke<ChampionBuild>("champion_build", {
      region,
      tier,
      patch,
      championId,
      position: lane,
      otherId: 0,
    })
      .then((value) => {
        if (loadedKey !== key) {
          return;
        }
        build = value;
        buildLoading = false;
      })
      .catch((reason) => {
        if (loadedKey !== key) {
          return;
        }
        build = null;
        buildError = message(reason, "빌드를 불러오지 못했습니다.");
        buildLoading = false;
      });
  });

  $effect(() => {
    const region = filters.region;
    const tier = filters.tier;
    const patch = filters.patch;
    if (!inShell() || !keepsPick(snapshot.phase)) {
      analysisKey = "";
      analysis = null;
      return;
    }
    const key = `${region}|${tier}|${patch}`;
    if (key === analysisKey) {
      return;
    }
    analysisKey = key;
    void invoke<{
      lanes: { id: string; champions: { name: string; imageUrl: string; tier: number; pickRate: number }[] }[];
    }>(
      "ranked_champion_analysis",
      { region, tier, patch },
    )
      .then((value) => {
        if (analysisKey !== key) {
          return;
        }
        analysis = value;
      })
      .catch(() => {
        if (analysisKey === key) {
          analysis = { lanes: [] };
        }
      });
  });

  async function applyLoadout(spell1Id: number, spell2Id: number, rune: RunePage, lane: string, champion: string) {
    applying = true;
    status = "";
    try {
      await invoke("apply_loadout", {
        spell1Id,
        spell2Id,
        primaryStyleId: rune.primaryStyleId,
        subStyleId: rune.subStyleId,
        perkIds: rune.perkIds,
        lane,
        champion,
      });
    } catch (reason) {
      status = message(reason, "적용하지 못했습니다.");
    } finally {
      applying = false;
    }
  }

  $effect(() => {
    if (!inShell() || applying || snapshot.phase !== "inChampSelect") {
      return;
    }
    const page = mine;
    const index = selectedSpell;
    const runeIndex = selectedRune;
    const lane = position;
    const champion = snapshot.me?.name || page?.champion.name || "";
    if (!page) {
      return;
    }
    const spell = page.spells[index] ?? page.spells[0];
    const rune = page.runes[runeIndex] ?? page.runes[0];
    const flashKey = flash.key;
    if (!spell || !rune || rune.perkIds.length !== 9) {
      return;
    }
    const [spell1Id, spell2Id] = spellSlots(spell.spell1Id, spell.spell2Id, flashKey);
    const key = `${page.champion.id}|${lane}|${champion}|${spell1Id}|${spell2Id}|${rune.perkIds.join(",")}`;
    if (key === appliedKey) {
      return;
    }
    appliedKey = key;
    void applyLoadout(spell1Id, spell2Id, rune, lane, champion);
  });

  function portrait(name: string): string {
    for (const lane of analysis?.lanes ?? []) {
      const row = lane.champions.find((champion) => champion.name === name);
      if (row?.imageUrl) {
        return row.imageUrl;
      }
    }
    return "";
  }

  function chooseEnemy(id: number) {
    if (id === selectedEnemyId) {
      return;
    }
    selectedEnemyId = id;
    counterLane = "";
  }

  async function hover(championId: number) {
    if (snapshot.phase !== "inChampSelect") {
      return;
    }
    status = "";
    try {
      await invoke("hover_champion", { championId });
    } catch (reason) {
      status = message(reason, "챔피언을 고르지 못했습니다.");
    }
  }

  const mine = $derived(snapshot.me && detail?.champion.id === snapshot.me.id ? detail : null);
  const picking = $derived(Boolean(snapshot.me && !snapshot.me.locked));
  const opponentBuild = $derived(
    !snapshot.me?.locked && selectedEnemy && build?.champion.id === selectedEnemy.id ? build : null,
  );
  const boardLoading = $derived(snapshot.me ? detailLoading : false);
  const boardError = $derived(snapshot.me ? detailError : "");
  const enemyCards = $derived(
    enemies.map((enemy) => {
      const row = mine?.matchups.find((matchup) => matchup.id === enemy.id) ?? null;
      const built = opponentBuild?.champion.id === enemy.id ? opponentBuild.champion.imageUrl : "";
      return {
        id: enemy.id,
        name: enemy.name,
        imageUrl: row?.imageUrl || portrait(enemy.name) || built,
        winRate: row ? row.winRate : null,
      };
    }),
  );
  const counters = $derived.by(() => {
    if (!opponentBuild) {
      return [];
    }
    return opponentBuild.matchups
      .filter((row) => row.games >= 100 && row.winRate < 0.5)
      .sort((left, right) => left.winRate - right.winRate)
      .map((row) => ({ ...row, winRate: 1 - row.winRate }));
  });

  const laneTiers = $derived.by(() => {
    const rows = analysis?.lanes.find((lane) => lane.id === position)?.champions ?? [];
    return Object.fromEntries(rows.map((row) => [row.name, row.tier]));
  });
  const title = $derived.by(() => {
    if (snapshot.me) {
      return { name: snapshot.me.name, imageUrl: mine?.champion.imageUrl ?? "" };
    }
    if (selectedEnemy) {
      const card = enemyCards.find((enemy) => enemy.id === selectedEnemy.id);
      return {
        name: selectedEnemy.name,
        imageUrl: card?.imageUrl || opponentBuild?.champion.imageUrl || "",
      };
    }
    return null;
  });
  const subject = $derived<"me" | "opponent" | "none">(
    snapshot.me ? "me" : selectedEnemy ? "opponent" : "none",
  );
</script>

<main>
  {#if showsChampionBoard(snapshot.phase, Boolean(snapshot.me || enemies.length > 0))}
    <ChampionBoard
      {title}
      {subject}
      detail={mine}
      {laneTiers}
      laneChoices={snapshot.me || selectedEnemy ? laneTabs : []}
      laneId={snapshot.me ? position : counterPosition}
      onLane={(id) => {
        if (snapshot.me) {
          pickedLane = id;
        } else {
          counterLane = id;
        }
      }}
      enemies={enemyCards}
      {selectedEnemyId}
      onEnemy={chooseEnemy}
      showRates={Boolean(snapshot.me)}
      chooseEnemy={!snapshot.me?.locked && snapshot.phase === "inChampSelect"}
      showCounters={!snapshot.me?.locked && Boolean(selectedEnemy)}
      counterLoading={buildLoading}
      counterError={buildError}
      counterLaneChoices={picking ? laneTabs : []}
      counterLaneId={counterPosition}
      onCounterLane={(id) => (counterLane = id)}
      {counters}
      matchup={null}
      bind:spellIndex={selectedSpell}
      bind:runeIndex={selectedRune}
      {status}
      loading={boardLoading}
      error={boardError}
      onHover={hover}
      onRetry={() => (reload += 1)}
      onRuneChange={(index, page) => {
        if (detail) {
          detail = withRunePage(detail, index, page);
        }
      }}
    />
  {:else}
    <p class="status">{snapshot.note}</p>
  {/if}
</main>

<style>
  .status {
    margin: 18px 0 0;
    color: #f4f1ea;
    font-size: 15px;
  }
</style>
