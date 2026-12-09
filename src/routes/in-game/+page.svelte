<script lang="ts">
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { onMount } from "svelte";
  import { deeplolIngameUrl } from "$lib/deeplol";
  import InGameRoster from "$lib/InGameRoster.svelte";
  import { filters } from "$lib/filters.svelte";
  import { gameVersion } from "$lib/spells";

  type Phase = "waitingForClient" | "connected" | "inChampSelect" | "inGame";

  type InGamePlayer = {
    side: string;
    me: boolean;
    championId: number;
    championName: string;
    championAlias: string;
    spell1Id: number;
    spell2Id: number;
    name: string;
    laneId: string;
    laneLabel: string;
    tier?: string;
    division?: string;
    leaguePoints?: number | null;
    provisional?: boolean;
    rankKnown?: boolean;
  };

  type ChampSelectSnapshot = {
    phase: Phase;
    players?: InGamePlayer[];
  };

  const waiting: ChampSelectSnapshot = {
    phase: "waitingForClient",
    players: [],
  };

  let snapshot = $state<ChampSelectSnapshot>(waiting);
  let version = $state("");

  const players = $derived(snapshot.players ?? []);
  const deeplolUrl = $derived.by(() => {
    const me = players.find((player) => player.me);
    return me ? deeplolIngameUrl(filters.region, me.name) : "";
  });

  $effect(() => {
    const patch = filters.patch;
    void gameVersion(patch).then((value) => {
      if (filters.patch === patch) {
        version = value;
      }
    });
  });

  function inShell(): boolean {
    return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
  }

  function openDeeplol(event: MouseEvent) {
    if (!inShell() || !deeplolUrl) {
      return;
    }
    event.preventDefault();
    void invoke("open_deeplol", { url: deeplolUrl });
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
</script>

<main>
  {#if snapshot.phase === "inGame" && players.length > 0}
    {#if deeplolUrl}
      <p class="tools">
        <a href={deeplolUrl} target="_blank" rel="noreferrer" onclick={openDeeplol}>DeepLOL 인게임 내용 보기</a>
      </p>
    {/if}
    <InGameRoster {players} {version} />
  {:else if snapshot.phase === "inGame"}
    <p class="status">참가자를 읽는 중</p>
  {:else if snapshot.phase === "waitingForClient"}
    <p class="status">롤 클라이언트가 켜지면 인게임 정보를 읽어 옵니다.</p>
  {:else}
    <p class="status">게임이 시작되면 챔피언, 스펠, 닉네임, 라인, 티어, LP가 여기에 표시됩니다.</p>
  {/if}
</main>

<style>
  .tools {
    margin: 0 0 14px;
  }

  .tools a {
    display: flex;
    align-items: center;
    justify-content: center;
    box-sizing: border-box;
    width: 100%;
    min-height: 56px;
    padding: 14px 20px;
    border: 1px solid #c8aa6e;
    border-radius: 10px;
    background: #243044;
    color: #f4f1ea;
    font-size: 22px;
    font-weight: 750;
    text-decoration: none;
  }

  .status {
    margin: 18px 0 0;
    color: #f4f1ea;
    font-size: 15px;
  }
</style>
