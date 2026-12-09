type StoredFilters = {
  region: string;
  tier: string;
  patch: string;
};

function stored(): StoredFilters {
  const fallback = { region: "kr", tier: "gold_plus", patch: "" };
  if (typeof localStorage === "undefined") {
    return fallback;
  }
  try {
    const parsed = JSON.parse(localStorage.getItem("lol-companion-filters") ?? "") as Partial<StoredFilters>;
    return {
      region: typeof parsed.region === "string" ? parsed.region : fallback.region,
      tier: typeof parsed.tier === "string" ? parsed.tier : fallback.tier,
      patch: typeof parsed.patch === "string" ? parsed.patch : fallback.patch,
    };
  } catch {
    return fallback;
  }
}

export const filters = $state(stored());

export function rememberFilters() {
  if (typeof localStorage === "undefined") {
    return;
  }
  localStorage.setItem(
    "lol-companion-filters",
    JSON.stringify({
      region: filters.region,
      tier: filters.tier,
      patch: filters.patch,
    }),
  );
}
