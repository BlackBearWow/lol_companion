export type PickPhase = "waitingForClient" | "connected" | "inChampSelect" | "inGame";

export function keepsPick(phase: PickPhase): boolean {
  return phase === "inChampSelect" || phase === "inGame";
}

export function showsChampionBoard(phase: PickPhase, hasPick: boolean): boolean {
  return phase === "inChampSelect" || (phase === "inGame" && hasPick);
}
