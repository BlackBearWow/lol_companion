import type { ChampionDetail, RunePage, RunePick } from "./build";

export type RuneColumn = "primary" | "secondary" | "shard";

function cloneRows(rows: RunePick[][]): RunePick[][] {
  return rows.map((row) => row.map((pick) => ({ ...pick })));
}

function selectedIds(rows: RunePick[][]): number[] {
  return rows.flatMap((row) => row.filter((pick) => pick.selected).map((pick) => pick.id));
}

function rowSelection(rows: RunePick[][]): { row: number; id: number }[] {
  const found: { row: number; id: number }[] = [];
  rows.forEach((picks, row) => {
    const pick = picks.find((item) => item.selected);
    if (pick) {
      found.push({ row, id: pick.id });
    }
  });
  return found;
}

function clearRow(rows: RunePick[][], rowIndex: number) {
  for (const pick of rows[rowIndex] ?? []) {
    pick.selected = false;
  }
}

function activate(row: RunePick[] | undefined, id: number): boolean {
  if (!row?.some((pick) => pick.id === id)) {
    return false;
  }
  if (row.some((pick) => pick.id === id && pick.selected)) {
    return false;
  }
  for (const pick of row) {
    pick.selected = pick.id === id;
  }
  return true;
}

export function chooseRune(page: RunePage, column: RuneColumn, rowIndex: number, id: number): RunePage | null {
  const primaryRows = cloneRows(page.primaryRows);
  const secondaryRows = cloneRows(page.secondaryRows);
  const shardRows = cloneRows(page.shardRows);

  if (column === "primary") {
    if (!activate(primaryRows[rowIndex], id)) {
      return null;
    }
  } else if (column === "shard") {
    if (!activate(shardRows[rowIndex], id)) {
      return null;
    }
  } else {
    const row = secondaryRows[rowIndex];
    const previousId = row?.find((pick) => pick.selected)?.id;
    if (!row?.some((pick) => pick.id === id) || previousId === id) {
      return null;
    }
    const selected = rowSelection(secondaryRows);
    const known = new Set(selected.map((item) => item.id));
    let order = (page.secondaryOrder ?? []).filter((item) => known.has(item));
    for (const item of selected) {
      if (!order.includes(item.id)) {
        order.push(item.id);
      }
    }
    if (previousId === undefined && order.length >= 2) {
      const drop = selected.find((item) => item.id === order[0]);
      if (drop) {
        clearRow(secondaryRows, drop.row);
      }
      order = order.slice(1);
    }
    for (const pick of row) {
      pick.selected = pick.id === id;
    }
    order = previousId === undefined ? [...order, id] : order.map((item) => (item === previousId ? id : item));
    return {
      ...page,
      primaryRows,
      secondaryRows,
      shardRows,
      secondaryOrder: order,
      perkIds: [...selectedIds(primaryRows), ...selectedIds(secondaryRows), ...selectedIds(shardRows)],
    };
  }

  return {
    ...page,
    primaryRows,
    secondaryRows,
    shardRows,
    perkIds: [...selectedIds(primaryRows), ...selectedIds(secondaryRows), ...selectedIds(shardRows)],
  };
}

export function withRunePage(detail: ChampionDetail, index: number, page: RunePage): ChampionDetail {
  return {
    ...detail,
    runes: detail.runes.map((row, rowIndex) => (rowIndex === index ? page : row)),
  };
}
