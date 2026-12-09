<script lang="ts">
  import { goto } from "$app/navigation";
  import { page } from "$app/state";
  import { invoke } from "@tauri-apps/api/core";
  import { listen } from "@tauri-apps/api/event";
  import { onMount } from "svelte";
  import type { Snippet } from "svelte";
  import { flash, setFlashKey } from "$lib/flash-key.svelte";
  import { filters } from "$lib/filters.svelte";
  import { flashIconUrl, gameVersion } from "$lib/spells";

  type Phase = "waitingForClient" | "connected" | "inChampSelect" | "inGame";

  type ChampSelectSnapshot = {
    phase: Phase;
  };

  let { children }: { children: Snippet } = $props();

  const path = $derived(page.url.pathname);
  let phase: Phase = "waitingForClient";
  let version = $state("");

  $effect(() => {
    const patch = filters.patch;
    void gameVersion(patch).then((value) => {
      if (filters.patch === patch) {
        version = value;
      }
    });
  });

  function followPhase(next: Phase) {
    if (phase === "inGame" && next === "inChampSelect") {
      return;
    }
    const enteredSelect = next === "inChampSelect" && phase !== "inChampSelect";
    const enteredGame = next === "inGame" && phase !== "inGame";
    phase = next;
    if (enteredGame && page.url.pathname !== "/in-game") {
      void goto("/in-game");
      return;
    }
    if (enteredSelect && page.url.pathname !== "/champ-select") {
      void goto("/champ-select");
    }
  }

  function inShell(): boolean {
    return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
  }

  onMount(() => {
    if (!inShell()) {
      return;
    }

    let sawEvent = false;
    let stop = () => {};
    listen<ChampSelectSnapshot>("champ-select", (event) => {
      sawEvent = true;
      followPhase(event.payload.phase);
    }).then(async (unlisten) => {
      stop = unlisten;
      if (sawEvent) {
        return;
      }
      const value = await invoke<ChampSelectSnapshot>("champ_select_snapshot").catch(() => null);
      if (!sawEvent && value) {
        followPhase(value.phase);
      }
    });
    return () => stop();
  });
</script>

<div class="app">
  <nav>
    <a href="/" aria-current={path === "/" ? "page" : undefined}>챔피언 분석</a>
    <a href="/champ-select" aria-current={path === "/champ-select" ? "page" : undefined}>챔피언 선택</a>
    <a href="/in-game" aria-current={path === "/in-game" ? "page" : undefined}>인게임</a>
    <div class="flash-slot">
      {#if version}
        <img src={flashIconUrl(version)} alt="" width="22" height="22" />
      {/if}
      <div class="flash" role="group" aria-label="점멸 위치">
        <button type="button" aria-label="점멸 D" aria-pressed={flash.key === "D"} class:on={flash.key === "D"} onclick={() => setFlashKey("D")}>D</button>
        <button type="button" aria-label="점멸 F" aria-pressed={flash.key === "F"} class:on={flash.key === "F"} onclick={() => setFlashKey("F")}>F</button>
      </div>
    </div>
  </nav>
  {@render children()}
</div>

<style>
  :global(html),
  :global(body) {
    margin: 0;
    height: 100%;
    overflow: hidden;
    background: #14181f;
    color: #f4f1ea;
    font-family: "Segoe UI", "Malgun Gothic", sans-serif;
  }

  .app {
    height: 100%;
    box-sizing: border-box;
    display: flex;
    flex-direction: column;
    padding: 16px 20px 12px;
  }

  nav {
    flex: none;
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 16px;
  }

  .flash-slot {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-left: auto;
  }

  .flash-slot img {
    display: block;
    width: 22px;
    height: 22px;
    border: 1px solid #2c3542;
    border-radius: 6px;
    background: #11161d;
  }

  .flash {
    display: flex;
    align-items: center;
    height: 24px;
    overflow: hidden;
    border: 1px solid #2c3542;
    border-radius: 6px;
    background: #1d232d;
  }

  .flash button {
    width: 22px;
    height: 24px;
    padding: 0;
    border: 0;
    border-radius: 0;
    background: transparent;
    color: #b7c0cc;
    font: inherit;
    font-size: 12px;
    font-weight: 700;
    cursor: pointer;
  }

  .flash button + button {
    border-left: 1px solid #2c3542;
  }

  .flash button.on {
    background: #6d5efc;
    color: #fff;
  }

  .app > :global(main) {
    flex: 1;
    min-height: 0;
    overflow: auto;
  }

  nav a {
    padding: 8px 14px;
    border: 1px solid #2c3542;
    border-radius: 8px;
    background: #1d232d;
    color: #f4f1ea;
    font-size: 14px;
    font-weight: 650;
    text-decoration: none;
  }

  nav a[aria-current="page"] {
    border-color: #c8aa6e;
    color: #c8aa6e;
  }
</style>
