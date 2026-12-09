import type { FlashKey } from "./spells";

function stored(): FlashKey {
  if (typeof localStorage === "undefined") {
    return "F";
  }
  return localStorage.getItem("lol-companion-flash") === "D" ? "D" : "F";
}

export const flash = $state({ key: stored() });

export function setFlashKey(key: FlashKey) {
  flash.key = key;
  if (typeof localStorage !== "undefined") {
    localStorage.setItem("lol-companion-flash", key);
  }
}
