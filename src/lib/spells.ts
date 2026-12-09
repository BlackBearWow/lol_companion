import type { Icon, SpellPair } from "./build";

export const FLASH_ID = 4;

export type FlashKey = "D" | "F";

export function spellSlots(spell1Id: number, spell2Id: number, flashKey: FlashKey): [number, number] {
  if (spell1Id !== FLASH_ID && spell2Id !== FLASH_ID) {
    return [spell1Id, spell2Id];
  }
  const other = spell1Id === FLASH_ID ? spell2Id : spell1Id;
  return flashKey === "D" ? [FLASH_ID, other] : [other, FLASH_ID];
}

let versions: Promise<string[]> | null = null;

function versionList(): Promise<string[]> {
  versions ??= fetch("https://ddragon.leagueoflegends.com/api/versions.json")
    .then((response) => (response.ok ? response.json() : []))
    .then((list) => (Array.isArray(list) ? list.filter((item) => typeof item === "string") : []))
    .catch(() => []);
  return versions;
}

export async function gameVersion(patch: string): Promise<string> {
  const list = await versionList();
  if (!patch) {
    return list[0] ?? "";
  }
  return list.find((version) => version === patch || version.startsWith(`${patch}.`)) ?? "";
}

const SPELL_FILES: Record<number, string> = {
  1: "SummonerBoost",
  3: "SummonerExhaust",
  4: "SummonerFlash",
  6: "SummonerHaste",
  7: "SummonerHeal",
  11: "SummonerSmite",
  12: "SummonerTeleport",
  13: "SummonerMana",
  14: "SummonerDot",
  21: "SummonerBarrier",
  30: "SummonerPoroRecall",
  31: "SummonerPoroThrow",
  32: "SummonerSnowball",
  39: "SummonerSnowURFSnowball_Mark",
};

const SPELL_NAMES: Record<number, string> = {
  1: "정화",
  3: "탈진",
  4: "점멸",
  6: "유체화",
  7: "회복",
  11: "강타",
  12: "순간이동",
  13: "총명",
  14: "점화",
  21: "방어막",
  30: "왕을 향해!",
  31: "포로 던지기",
  32: "표식",
  39: "표식",
};

export function flashIconUrl(version: string): string {
  return spellIconUrl(version, FLASH_ID);
}

export function spellIconUrl(version: string, id: number): string {
  const file = SPELL_FILES[id];
  if (!version || !file) {
    return "";
  }
  return `https://opgg-static.akamaized.net/meta/images/lol/${version}/spell/${file}.png?image=q_auto:good,f_png,w_64`;
}

export function spellName(id: number): string {
  return SPELL_NAMES[id] ?? "";
}

export function championIconUrl(version: string, alias: string): string {
  if (!version || !alias) {
    return "";
  }
  return `https://opgg-static.akamaized.net/meta/images/lol/${version}/champion/${alias}.png?image=q_auto:good,f_png,w_64`;
}

export function orderedSpellIcons(spell: SpellPair, flashKey: FlashKey): Icon[] {
  const [left, right] = spellSlots(spell.spell1Id, spell.spell2Id, flashKey);
  const icons = new Map(spell.spells.map((icon) => [icon.id, icon]));
  return [left, right].flatMap((id) => {
    const icon = icons.get(id);
    return icon ? [icon] : [];
  });
}
