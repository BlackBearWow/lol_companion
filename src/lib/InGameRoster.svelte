<script lang="ts">
  import { championIconUrl, spellIconUrl, spellName } from "$lib/spells";

  type Player = {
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

  const tierLabel: Record<string, string> = {
    IRON: "아이언",
    BRONZE: "브론즈",
    SILVER: "실버",
    GOLD: "골드",
    PLATINUM: "플래티넘",
    EMERALD: "에메랄드",
    DIAMOND: "다이아몬드",
    MASTER: "마스터",
    GRANDMASTER: "그랜드마스터",
    CHALLENGER: "챌린저",
  };

  function tierText(player: Player): string {
    if (!player.rankKnown) {
      return "";
    }
    const tier = player.tier ?? "";
    if (!tier) {
      return player.provisional ? "배치" : "언랭";
    }
    const name = tierLabel[tier] ?? tier;
    return player.division ? `${name} ${player.division}` : name;
  }

  function lpText(player: Player): string {
    if (!player.tier || player.leaguePoints == null) {
      return "";
    }
    return `${player.leaguePoints.toLocaleString("ko-KR")} LP`;
  }

  let { players, version }: { players: Player[]; version: string } = $props();

  const allies = $derived(players.filter((player) => player.side === "ally" || player.side === "blue"));
  const enemies = $derived(players.filter((player) => player.side === "enemy" || player.side === "red"));
  const splitByColor = $derived(players.some((player) => player.side === "blue" || player.side === "red"));
  const allyTitle = $derived(splitByColor ? "블루" : "아군");
  const enemyTitle = $derived(splitByColor ? "레드" : "적군");
</script>

{#snippet spell(id: number, slot: string)}
  {@const icon = spellIconUrl(version, id)}
  {@const label = spellName(id)}
  {#if icon}
    <img src={icon} alt={label} title="{label} {slot}" width="24" height="24" />
  {/if}
{/snippet}

{#snippet row(player: Player)}
  {@const face = championIconUrl(version, player.championAlias)}
  {@const rank = tierText(player)}
  {@const lp = lpText(player)}
  <li class:me={player.me} aria-label="{player.me ? '나 ' : ''}{player.laneLabel} {player.championName} {player.name} {rank} {lp}">
    <span class="lane">{player.laneLabel}</span>
    <span class="champion">
      {#if face}
        <img src={face} alt="" width="28" height="28" />
      {/if}
      <span>{player.championName}</span>
    </span>
    <span class="spells">
      {@render spell(player.spell1Id, "D")}
      {@render spell(player.spell2Id, "F")}
    </span>
    <span class="who">
      <span class="nick">{player.name}</span>
      {#if rank}
        <span class="rank">
          <b class={player.tier ? `tier-${player.tier.toLowerCase()}` : ""}>{rank}</b>
          {#if lp}<span class="lp">{lp}</span>{/if}
        </span>
      {/if}
    </span>
  </li>
{/snippet}

{#snippet team(title: string, rows: Player[])}
  {#if rows.length > 0}
    <section>
      <h2>{title}</h2>
      <ul>
        {#each rows as player, index (`${player.side}:${index}:${player.championId}:${player.name}`)}
          {@render row(player)}
        {/each}
      </ul>
    </section>
  {/if}
{/snippet}

<div class="teams">
  {@render team(allyTitle, allies)}
  {@render team(enemyTitle, enemies)}
</div>

<style>
  .teams {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(320px, 1fr));
    gap: 16px;
  }

  h2 {
    margin: 0 0 8px;
    color: #c8aa6e;
    font-size: 14px;
    font-weight: 700;
  }

  ul {
    display: flex;
    flex-direction: column;
    gap: 6px;
    margin: 0;
    padding: 0;
    list-style: none;
  }

  li {
    display: grid;
    grid-template-columns: 40px minmax(0, 1.2fr) 52px minmax(0, 1fr);
    gap: 8px;
    align-items: center;
    min-height: 40px;
    padding: 6px 8px;
    border: 1px solid #2c3542;
    border-radius: 8px;
    background: #1d232d;
  }

  li.me {
    border-color: #c8aa6e;
  }

  .lane {
    color: #c8aa6e;
    font-size: 12px;
    font-weight: 700;
  }

  .champion,
  .spells,
  .who,
  .nick,
  .rank {
    min-width: 0;
  }

  .champion {
    display: flex;
    align-items: center;
    gap: 8px;
  }

  .champion span,
  .nick {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .champion span {
    font-size: 13px;
    font-weight: 650;
  }

  .who {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .nick {
    color: #b7c0cc;
    font-size: 12px;
  }

  .rank {
    display: flex;
    gap: 6px;
    align-items: baseline;
  }

  .rank b,
  .lp {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .rank b {
    color: #b7c0cc;
    font-size: 12px;
    font-weight: 700;
  }

  .lp {
    flex: none;
    color: #8d97a6;
    font-size: 11px;
  }

  .rank b.tier-iron { color: #8b8b8b; }
  .rank b.tier-bronze { color: #b5734a; }
  .rank b.tier-silver { color: #aebcc4; }
  .rank b.tier-gold { color: #c8aa6e; }
  .rank b.tier-platinum { color: #4f9d9a; }
  .rank b.tier-emerald { color: #2f9d6a; }
  .rank b.tier-diamond { color: #6f8cff; }
  .rank b.tier-master { color: #b45cff; }
  .rank b.tier-grandmaster { color: #e35d5d; }
  .rank b.tier-challenger { color: #f4c874; }

  img {
    display: block;
    border-radius: 4px;
    background: #11161d;
  }

  .spells {
    display: flex;
    gap: 4px;
  }
</style>
