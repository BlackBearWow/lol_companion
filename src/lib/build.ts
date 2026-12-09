export type Icon = {
  id: number;
  name: string;
  imageUrl: string;
};

export type ItemStat = {
  label: string;
  value: string;
};

export type ItemStack = Icon & {
  count: number;
  gold: number;
  stats: ItemStat[];
  effect: string;
};

export type RankedItem = {
  item: ItemStack;
  winRate: number;
  games: number;
};

export type ItemPlan = {
  items: ItemStack[];
  winRate: number;
  pickRate: number;
  games: number;
};

export type SpellPair = {
  spells: Icon[];
  spell1Id: number;
  spell2Id: number;
  winRate: number;
  pickRate: number;
  games: number;
};

export type SkillTip = {
  letter: string;
  name: string;
  imageUrl: string;
  description: string;
  cost: string;
  cooldown: string;
};

export type SkillPlan = {
  priority: string[];
  order: string[];
  winRate: number;
  pickRate: number;
  games: number;
  skills: SkillTip[];
};

export type RunePick = {
  id: number;
  name: string;
  imageUrl: string;
  selected: boolean;
  description: string;
};

export type RunePage = {
  primaryStyleId: number;
  subStyleId: number;
  primaryName: string;
  subName: string;
  primaryIcon: string;
  subIcon: string;
  winRate: number;
  pickRate: number;
  games: number;
  perkIds: number[];
  primaryRows: RunePick[][];
  secondaryRows: RunePick[][];
  shardRows: RunePick[][];
  secondaryOrder?: number[];
};

export type RuneLoadout = {
  primaryStyleId: number;
  subStyleId: number;
  primaryName: string;
  subName: string;
  perks: Icon[];
  shards: Icon[];
  perkIds: number[];
  winRate: number;
  pickRate: number;
  games: number;
};

export type Matchup = {
  id: number;
  name: string;
  imageUrl: string;
  winRate: number;
  games: number;
};

export type ChampionFace = {
  id: number;
  name: string;
  imageUrl: string;
};

export type ChampionDetail = {
  region: string;
  tier: string;
  patch: string;
  position: string;
  champion: ChampionFace;
  spells: SpellPair[];
  skill: SkillPlan | null;
  runes: RunePage[];
  starters: ItemPlan[];
  boots: ItemPlan[];
  cores: ItemPlan[];
  fourthItems: RankedItem[];
  fifthItems: RankedItem[];
  matchups: Matchup[];
};

export type ChampionBuild = {
  region: string;
  tier: string;
  patch: string;
  position: string;
  champion: ChampionFace;
  other: ChampionFace | null;
  spells: SpellPair[];
  skill: SkillPlan | null;
  starter: ItemStack[];
  boots: ItemStack[];
  supportItem: ItemStack | null;
  core: ItemPlan | null;
  rune: RuneLoadout | null;
  matchups: Matchup[];
};
