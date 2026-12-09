const REGIONS = new Set([
  "na",
  "me",
  "euw",
  "eune",
  "oce",
  "kr",
  "jp",
  "br",
  "las",
  "lan",
  "ru",
  "tr",
  "sea",
  "tw",
  "vn",
]);

export function deeplolIngameUrl(region: string, riotId: string): string {
  const server = region.trim().toLowerCase();
  if (!REGIONS.has(server)) {
    return "";
  }
  const split = riotId.lastIndexOf("#");
  if (split <= 0 || split >= riotId.length - 1) {
    return "";
  }
  const game = riotId.slice(0, split).trim();
  const tag = riotId.slice(split + 1).trim();
  if (!game || !tag) {
    return "";
  }
  return `https://www.deeplol.gg/summoner/${server}/${encodeURIComponent(`${game}-${tag}`)}/ingame`;
}
