use std::collections::HashMap;

use serde::Serialize;
use serde_json::Value;

pub type ChampionNames = HashMap<i64, String>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChampSelectSnapshot {
    pub phase: Phase,
    pub note: String,
    pub lane: Option<LaneView>,
    pub me: Option<ChampionView>,
    pub opponent: Option<ChampionView>,
    pub enemies: Vec<ChampionView>,
    pub players: Vec<InGamePlayer>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    WaitingForClient,
    Connected,
    InChampSelect,
    InGame,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaneView {
    pub id: String,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChampionView {
    pub id: i64,
    pub name: String,
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct InGamePlayer {
    pub side: String,
    pub me: bool,
    pub champion_id: i64,
    pub champion_name: String,
    pub champion_alias: String,
    pub spell1_id: i64,
    pub spell2_id: i64,
    pub name: String,
    pub lane_id: String,
    pub lane_label: String,
    pub tier: String,
    pub division: String,
    pub league_points: Option<i64>,
    pub provisional: bool,
    pub rank_known: bool,
    #[serde(skip)]
    pub puuid: String,
    #[serde(skip)]
    pub internal_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SoloRank {
    pub tier: String,
    pub division: String,
    pub league_points: Option<i64>,
    pub provisional: bool,
}

pub fn solo_rank(entry: &Value) -> SoloRank {
    let tier = text_at(entry, "tier").to_ascii_uppercase();
    let tier = if matches!(
        tier.as_str(),
        "IRON"
            | "BRONZE"
            | "SILVER"
            | "GOLD"
            | "PLATINUM"
            | "EMERALD"
            | "DIAMOND"
            | "MASTER"
            | "GRANDMASTER"
            | "CHALLENGER"
    ) {
        tier
    } else {
        String::new()
    };
    let division = if tier.is_empty()
        || matches!(tier.as_str(), "MASTER" | "GRANDMASTER" | "CHALLENGER")
    {
        String::new()
    } else {
        match text_at(entry, "division").to_ascii_uppercase().as_str() {
            "I" | "1" => "1".to_string(),
            "II" | "2" => "2".to_string(),
            "III" | "3" => "3".to_string(),
            "IV" | "4" => "4".to_string(),
            _ => String::new(),
        }
    };
    let league_points = if tier.is_empty() {
        None
    } else {
        entry.get("leaguePoints").and_then(Value::as_i64)
    };
    SoloRank {
        tier,
        division,
        league_points,
        provisional: entry
            .get("isProvisional")
            .and_then(Value::as_bool)
            .unwrap_or(false),
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LocalPlayer {
    pub puuid: String,
    pub summoner_id: i64,
    pub internal_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LiveUpdate {
    Session(ChampSelectSnapshot),
    Gameflow {
        phase: String,
        queue_id: Option<i64>,
        session: Option<Value>,
    },
    Left,
    Ignore,
}

impl ChampSelectSnapshot {
    pub fn waiting() -> Self {
        Self {
            phase: Phase::WaitingForClient,
            note: "롤 클라이언트가 켜지면 챔피언 선택을 읽어 옵니다.".to_string(),
            lane: None,
            me: None,
            opponent: None,
            enemies: Vec::new(),
            players: Vec::new(),
        }
    }

    pub fn connected(note: impl Into<String>) -> Self {
        Self {
            phase: Phase::Connected,
            note: note.into(),
            lane: None,
            me: None,
            opponent: None,
            enemies: Vec::new(),
            players: Vec::new(),
        }
    }
}

pub fn view_for_client(
    game_phase: &str,
    queue_id: Option<i64>,
    select: Option<ChampSelectSnapshot>,
    last_pick: &mut Option<ChampSelectSnapshot>,
    players: Vec<InGamePlayer>,
) -> ChampSelectSnapshot {
    if game_phase == "ChampSelect" {
        if let Some(snapshot) = select {
            *last_pick = Some(snapshot.clone());
            return snapshot;
        }
        if let Some(snapshot) = last_pick.clone() {
            return snapshot;
        }
        return ChampSelectSnapshot::connected("챔피언 선택 정보를 읽고 있습니다.");
    }

    if matches!(game_phase, "GameStart" | "InProgress") {
        if let Some(rebuilt) = pick_from_players(&players) {
            *last_pick = Some(ChampSelectSnapshot {
                phase: Phase::InChampSelect,
                note: String::new(),
                lane: rebuilt.lane.clone(),
                me: Some(rebuilt.me.clone()),
                opponent: rebuilt.opponent.clone(),
                enemies: rebuilt.enemies.clone(),
                players: Vec::new(),
            });
            return ChampSelectSnapshot {
                phase: Phase::InGame,
                note: "게임이 진행 중입니다.".to_string(),
                lane: rebuilt.lane,
                me: Some(rebuilt.me),
                opponent: rebuilt.opponent,
                enemies: rebuilt.enemies,
                players,
            };
        }
        if let Some(snapshot) = last_pick.clone() {
            return ChampSelectSnapshot {
                phase: Phase::InGame,
                note: "게임이 진행 중입니다.".to_string(),
                players,
                ..snapshot
            };
        }
        return ChampSelectSnapshot {
            phase: Phase::InGame,
            note: "게임이 진행 중입니다.".to_string(),
            lane: None,
            me: None,
            opponent: None,
            enemies: Vec::new(),
            players,
        };
    }
    *last_pick = None;

    ChampSelectSnapshot::connected(note_for(game_phase, queue_id))
}

struct RebuiltPick {
    lane: Option<LaneView>,
    me: ChampionView,
    opponent: Option<ChampionView>,
    enemies: Vec<ChampionView>,
}

fn pick_from_players(players: &[InGamePlayer]) -> Option<RebuiltPick> {
    let me = players.iter().find(|player| player.me && player.champion_id > 0)?;
    let enemy_side = match me.side.as_str() {
        "ally" => "enemy",
        "blue" => "red",
        "red" => "blue",
        _ => return None,
    };
    let enemies = players
        .iter()
        .filter(|player| player.side == enemy_side && player.champion_id > 0)
        .map(champion_from_player)
        .collect();
    let opponent = if me.lane_id.is_empty() {
        None
    } else {
        players
            .iter()
            .find(|player| {
                player.side == enemy_side && player.champion_id > 0 && player.lane_id == me.lane_id
            })
            .map(champion_from_player)
    };
    let lane = if me.lane_id.is_empty() || me.lane_label.is_empty() {
        None
    } else {
        Some(LaneView {
            id: me.lane_id.clone(),
            label: me.lane_label.clone(),
        })
    };
    Some(RebuiltPick {
        lane,
        me: champion_from_player(me),
        opponent,
        enemies,
    })
}

fn champion_from_player(player: &InGamePlayer) -> ChampionView {
    ChampionView {
        id: player.champion_id,
        name: if player.champion_name.is_empty() {
            format!("#{}", player.champion_id)
        } else {
            player.champion_name.clone()
        },
        locked: true,
    }
}

pub fn assign_champion_ids(
    players: &mut [InGamePlayer],
    names: &ChampionNames,
    aliases: &HashMap<i64, String>,
) {
    let by_alias: HashMap<String, i64> = aliases
        .iter()
        .map(|(id, alias)| (alias.to_ascii_lowercase(), *id))
        .collect();
    let by_name: HashMap<&str, i64> = names.iter().map(|(id, name)| (name.as_str(), *id)).collect();
    for player in players.iter_mut() {
        if player.champion_id > 0 {
            if player.champion_name.is_empty() {
                if let Some(name) = names.get(&player.champion_id) {
                    player.champion_name = name.clone();
                }
            }
            continue;
        }
        let id = by_alias
            .get(&player.champion_alias.to_ascii_lowercase())
            .copied()
            .or_else(|| by_name.get(player.champion_name.as_str()).copied());
        let Some(id) = id else {
            continue;
        };
        player.champion_id = id;
        if player.champion_name.is_empty() {
            player.champion_name = names.get(&id).cloned().unwrap_or_default();
        }
        if player.champion_alias.is_empty() {
            player.champion_alias = aliases.get(&id).cloned().unwrap_or_default();
        }
    }
}

pub fn note_for(game_phase: &str, queue_id: Option<i64>) -> &'static str {
    match (game_phase, queue_id) {
        ("Lobby", Some(3140)) => {
            "연습 도구 로비에 연결됨. 게임 시작을 누르면 챔피언 선택이 나옵니다."
        }
        ("Lobby", _) => "로비에 연결됨. 챔피언 선택이 시작되면 여기에 표시됩니다.",
        ("Matchmaking", _) => "게임을 찾고 있습니다.",
        ("ReadyCheck", _) => "대전 수락을 기다리고 있습니다.",
        ("GameStart", _) | ("InProgress", _) => "게임이 진행 중입니다.",
        ("WaitingForStats", _) | ("PreEndOfGame", _) | ("EndOfGame", _) => "게임이 끝났습니다.",
        _ => "클라이언트에 연결됨.",
    }
}

pub fn names_from_summary(value: &Value) -> ChampionNames {
    let Some(list) = value.as_array() else {
        return HashMap::new();
    };
    let mut names = HashMap::new();
    for item in list {
        let Some(id) = item.get("id").and_then(Value::as_i64) else {
            continue;
        };
        let Some(name) = item.get("name").and_then(Value::as_str) else {
            continue;
        };
        if id > 0 && !name.is_empty() {
            names.insert(id, name.to_string());
        }
    }
    names
}

pub fn aliases_from_summary(value: &Value) -> HashMap<i64, String> {
    let Some(list) = value.as_array() else {
        return HashMap::new();
    };
    let mut aliases = HashMap::new();
    for item in list {
        let Some(id) = item.get("id").and_then(Value::as_i64) else {
            continue;
        };
        let Some(alias) = item.get("alias").and_then(Value::as_str) else {
            continue;
        };
        if id > 0 && !alias.is_empty() {
            aliases.insert(id, alias.to_string());
        }
    }
    aliases
}

pub fn snapshot_from_session(value: &Value, names: &ChampionNames) -> Option<ChampSelectSnapshot> {
    let session: Session = serde_json::from_value(value.clone()).ok()?;
    let me = session
        .my_team
        .iter()
        .find(|player| player.cell_id == session.local_player_cell_id);
    let lane = me.and_then(|player| lane_of(&player.assigned_position));
    let opponent = me.and_then(|player| lane_opponent(player, &session.their_team));
    let enemies = session
        .their_team
        .iter()
        .filter_map(|player| champion_view(player, names))
        .collect();

    Some(ChampSelectSnapshot {
        phase: Phase::InChampSelect,
        note: String::new(),
        lane: lane.map(LaneView::from),
        me: me.and_then(|player| champion_view(player, names)),
        opponent: opponent.and_then(|player| champion_view(player, names)),
        enemies,
        players: Vec::new(),
    })
}

pub fn live_update(text: &str, names: &ChampionNames) -> LiveUpdate {
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return LiveUpdate::Ignore;
    };
    let Some(items) = value.as_array() else {
        return LiveUpdate::Ignore;
    };
    if items.len() < 3 {
        return LiveUpdate::Ignore;
    }
    let Some(body) = items[2].as_object() else {
        return LiveUpdate::Ignore;
    };
    let Some(uri) = body.get("uri").and_then(Value::as_str) else {
        return LiveUpdate::Ignore;
    };
    if uri == "/lol-gameflow/v1/gameflow-phase" {
        return match body.get("data").and_then(Value::as_str) {
            Some(phase) if !phase.is_empty() => LiveUpdate::Gameflow {
                phase: phase.to_string(),
                queue_id: None,
                session: None,
            },
            _ => LiveUpdate::Ignore,
        };
    }
    if uri == "/lol-gameflow/v1/session" {
        let Some(data) = body.get("data").filter(|data| data.is_object()) else {
            return LiveUpdate::Ignore;
        };
        let Some(phase) = data.get("phase").and_then(Value::as_str) else {
            return LiveUpdate::Ignore;
        };
        let playing = matches!(phase, "GameStart" | "InProgress");
        return LiveUpdate::Gameflow {
            phase: phase.to_string(),
            queue_id: data
                .pointer("/gameData/queue/id")
                .and_then(Value::as_i64),
            session: if playing { Some(data.clone()) } else { None },
        };
    }
    if uri != "/lol-champ-select/v1/session" {
        return LiveUpdate::Ignore;
    }
    if body.get("eventType").and_then(Value::as_str) == Some("Delete") {
        return LiveUpdate::Left;
    }
    match body.get("data") {
        Some(data) if data.is_object() => match snapshot_from_session(data, names) {
            Some(snapshot) => LiveUpdate::Session(snapshot),
            None => LiveUpdate::Ignore,
        },
        _ => LiveUpdate::Left,
    }
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Session {
    local_player_cell_id: i64,
    #[serde(default)]
    my_team: Vec<Player>,
    #[serde(default)]
    their_team: Vec<Player>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Player {
    cell_id: i64,
    #[serde(default)]
    champion_id: i64,
    #[serde(default)]
    champion_pick_intent: i64,
    #[serde(default)]
    assigned_position: String,
}

struct Lane {
    id: &'static str,
    label: &'static str,
}

impl From<Lane> for LaneView {
    fn from(lane: Lane) -> Self {
        Self {
            id: lane.id.to_string(),
            label: lane.label.to_string(),
        }
    }
}

fn lane_of(position: &str) -> Option<Lane> {
    let lane = match position.trim().to_ascii_lowercase().as_str() {
        "top" => Lane {
            id: "top",
            label: "탑",
        },
        "jungle" => Lane {
            id: "jungle",
            label: "정글",
        },
        "middle" | "mid" => Lane {
            id: "middle",
            label: "미드",
        },
        "bottom" | "bot" => Lane {
            id: "bottom",
            label: "원딜",
        },
        "utility" | "support" => Lane {
            id: "utility",
            label: "서포터",
        },
        _ => return None,
    };
    Some(lane)
}

pub fn players_from_gameflow(
    value: &Value,
    names: &ChampionNames,
    aliases: &HashMap<i64, String>,
    local: &LocalPlayer,
) -> Vec<InGamePlayer> {
    let Some(data) = value.get("gameData") else {
        return Vec::new();
    };
    let team_one = flow_team(data.get("teamOne"));
    let team_two = flow_team(data.get("teamTwo"));
    let selections = flow_selections(data.get("playerChampionSelections"));
    let local_on_one = team_one.iter().any(|player| is_local(player, local));
    let local_on_two = team_two.iter().any(|player| is_local(player, local));
    let mut players = Vec::new();
    push_team(
        &mut players,
        &team_one,
        true,
        local_on_one,
        local_on_two,
        &selections,
        names,
        aliases,
        local,
    );
    push_team(
        &mut players,
        &team_two,
        false,
        local_on_one,
        local_on_two,
        &selections,
        names,
        aliases,
        local,
    );
    let mut used = vec![false; selections.len()];
    for player in team_one.iter().chain(&team_two) {
        if let Some(index) = find_selection_index(player, &selections) {
            used[index] = true;
        }
    }
    let omitted: Vec<&FlowSelection> = selections
        .iter()
        .enumerate()
        .filter(|(index, row)| !used[*index] && row.champion_id > 0)
        .map(|(_, row)| row)
        .collect();
    if !omitted.is_empty() {
        let on_one = team_one.len() < team_two.len();
        let lane = missing_lane(if on_one { &team_one } else { &team_two });
        for (index, row) in omitted.iter().enumerate() {
            let (lane_id, lane_label) = if index == 0 {
                match &lane {
                    Some(lane) => (lane.id.to_string(), lane.label.to_string()),
                    None => (String::new(), String::new()),
                }
            } else {
                (String::new(), String::new())
            };
            players.push(InGamePlayer {
                side: team_side(on_one, local_on_one, local_on_two).to_string(),
                me: false,
                champion_id: row.champion_id,
                champion_name: names
                    .get(&row.champion_id)
                    .cloned()
                    .unwrap_or_else(|| format!("#{}", row.champion_id)),
                champion_alias: aliases
                    .get(&row.champion_id)
                    .cloned()
                    .unwrap_or_default(),
                spell1_id: row.spell1_id,
                spell2_id: row.spell2_id,
                name: String::new(),
                lane_id,
                lane_label,
                puuid: row.puuid.clone(),
                internal_name: row.summoner_internal_name.trim().to_string(),
                ..InGamePlayer::default()
            });
        }
    }
    players.sort_by(|left, right| {
        side_rank(&left.side)
            .cmp(&side_rank(&right.side))
            .then_with(|| lane_rank(&left.lane_id).cmp(&lane_rank(&right.lane_id)))
    });
    players
}

pub fn players_from_live(value: &Value, me: &str) -> Vec<InGamePlayer> {
    let Some(list) = value.as_array() else {
        return Vec::new();
    };
    let mut rows = Vec::new();
    for player in list {
        let name = live_name(player);
        let champion_name = text_at(player, "championName");
        if name.is_empty() && champion_name.is_empty() {
            continue;
        }
        let team = text_at(player, "team");
        let (lane_id, lane_label) = match lane_of(&text_at(player, "position")) {
            Some(lane) => (lane.id.to_string(), lane.label.to_string()),
            None => (String::new(), String::new()),
        };
        rows.push(LiveRow {
            team,
            me: !me.is_empty() && name.eq_ignore_ascii_case(me.trim()),
            champion_name,
            champion_alias: champion_alias(&text_at(player, "rawChampionName")),
            spell1_id: spell_id_from_raw(&text_at(
                &player
                    .pointer("/summonerSpells/summonerSpellOne")
                    .cloned()
                    .unwrap_or(Value::Null),
                "rawDisplayName",
            )),
            spell2_id: spell_id_from_raw(&text_at(
                &player
                    .pointer("/summonerSpells/summonerSpellTwo")
                    .cloned()
                    .unwrap_or(Value::Null),
                "rawDisplayName",
            )),
            name,
            lane_id,
            lane_label,
        });
    }
    let ally_team = rows.iter().find(|row| row.me).map(|row| row.team.clone());
    let mut players = rows
        .into_iter()
        .map(|row| InGamePlayer {
            side: match ally_team.as_deref() {
                Some(team) if row.team == team => "ally".to_string(),
                Some(_) => "enemy".to_string(),
                None if row.team.eq_ignore_ascii_case("ORDER") => "blue".to_string(),
                None => "red".to_string(),
            },
            me: row.me,
            champion_id: 0,
            champion_name: row.champion_name,
            champion_alias: row.champion_alias,
            spell1_id: row.spell1_id,
            spell2_id: row.spell2_id,
            name: row.name,
            lane_id: row.lane_id,
            lane_label: row.lane_label,
            puuid: String::new(),
            internal_name: String::new(),
            ..InGamePlayer::default()
        })
        .collect::<Vec<_>>();
    players.sort_by(|left, right| {
        side_rank(&left.side)
            .cmp(&side_rank(&right.side))
            .then_with(|| lane_rank(&left.lane_id).cmp(&lane_rank(&right.lane_id)))
    });
    players
}

struct LiveRow {
    team: String,
    me: bool,
    champion_name: String,
    champion_alias: String,
    spell1_id: i64,
    spell2_id: i64,
    name: String,
    lane_id: String,
    lane_label: String,
}

fn live_name(player: &Value) -> String {
    let riot = text_at(player, "riotId");
    if !riot.is_empty() {
        return riot;
    }
    let game = text_at(player, "riotIdGameName");
    let tag = text_at(player, "riotIdTagLine");
    if !game.is_empty() && !tag.is_empty() {
        return format!("{game}#{tag}");
    }
    if !game.is_empty() {
        return game;
    }
    text_at(player, "summonerName")
}

fn text_at(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string()
}

fn champion_alias(raw: &str) -> String {
    raw.trim()
        .rsplit('_')
        .next()
        .unwrap_or("")
        .trim()
        .to_string()
}

fn spell_id_from_raw(raw: &str) -> i64 {
    let Some(token) = raw
        .split("SummonerSpell_")
        .nth(1)
        .and_then(|rest| rest.split("_DisplayName").next())
    else {
        return 0;
    };
    const SPELLS: &[(&str, i64)] = &[
        ("SummonerFlash", 4),
        ("SummonerSmite", 11),
        ("SummonerTeleport", 12),
        ("SummonerBoost", 1),
        ("SummonerExhaust", 3),
        ("SummonerHaste", 6),
        ("SummonerHeal", 7),
        ("SummonerMana", 13),
        ("SummonerDot", 14),
        ("SummonerBarrier", 21),
        ("SummonerPoroRecall", 30),
        ("SummonerPoroThrow", 31),
        ("SummonerSnowball", 32),
    ];
    SPELLS
        .iter()
        .find(|(name, _)| token.starts_with(name))
        .map(|(_, id)| *id)
        .unwrap_or(0)
}

fn missing_lane(team: &[FlowPlayer]) -> Option<Lane> {
    let present: Vec<&str> = team
        .iter()
        .filter_map(|player| lane_of(&player.selected_position).map(|lane| lane.id))
        .collect();
    let missing: Vec<&str> = ["top", "jungle", "middle", "bottom", "utility"]
        .into_iter()
        .filter(|lane| !present.contains(lane))
        .collect();
    if missing.len() == 1 {
        lane_of(missing[0])
    } else {
        None
    }
}

fn flow_team(value: Option<&Value>) -> Vec<FlowPlayer> {
    value
        .and_then(|value| serde_json::from_value(value.clone()).ok())
        .unwrap_or_default()
}

fn flow_selections(value: Option<&Value>) -> Vec<FlowSelection> {
    value
        .and_then(|value| serde_json::from_value(value.clone()).ok())
        .unwrap_or_default()
}

fn push_team(
    out: &mut Vec<InGamePlayer>,
    team: &[FlowPlayer],
    on_one: bool,
    local_on_one: bool,
    local_on_two: bool,
    selections: &[FlowSelection],
    names: &ChampionNames,
    aliases: &HashMap<i64, String>,
    local: &LocalPlayer,
) {
    for player in team {
        let selection = find_selection(player, selections);
        let champion_id = selection
            .map(|row| row.champion_id)
            .filter(|id| *id > 0)
            .unwrap_or(player.champion_id);
        let name = riot_name(player);
        if champion_id <= 0
            && name.is_empty()
            && player.puuid.is_empty()
            && player.summoner_internal_name.trim().is_empty()
            && player.summoner_id <= 0
        {
            continue;
        }
        let (spell1_id, spell2_id) = match selection {
            Some(row) if row.spell1_id > 0 || row.spell2_id > 0 => (row.spell1_id, row.spell2_id),
            _ => (player.spell1_id, player.spell2_id),
        };
        let (lane_id, lane_label) = match lane_of(&player.selected_position) {
            Some(lane) => (lane.id.to_string(), lane.label.to_string()),
            None => (String::new(), String::new()),
        };
        out.push(InGamePlayer {
            side: team_side(on_one, local_on_one, local_on_two).to_string(),
            me: is_local(player, local),
            champion_id,
            champion_name: if champion_id > 0 {
                names
                    .get(&champion_id)
                    .cloned()
                    .unwrap_or_else(|| format!("#{champion_id}"))
            } else {
                String::new()
            },
            champion_alias: aliases.get(&champion_id).cloned().unwrap_or_default(),
            spell1_id,
            spell2_id,
            name,
            lane_id,
            lane_label,
            puuid: player.puuid.clone(),
            internal_name: player.summoner_internal_name.trim().to_string(),
            ..InGamePlayer::default()
        });
    }
}

fn find_selection<'a>(player: &FlowPlayer, selections: &'a [FlowSelection]) -> Option<&'a FlowSelection> {
    find_selection_index(player, selections).map(|index| &selections[index])
}

fn find_selection_index(player: &FlowPlayer, selections: &[FlowSelection]) -> Option<usize> {
    if !player.puuid.is_empty() {
        if let Some(index) = selections.iter().position(|row| row.puuid == player.puuid) {
            return Some(index);
        }
    }
    let internal = player.summoner_internal_name.trim();
    if internal.is_empty() {
        return None;
    }
    selections
        .iter()
        .position(|row| row.summoner_internal_name.eq_ignore_ascii_case(internal))
}

fn riot_name(player: &FlowPlayer) -> String {
    let game = player.game_name.trim();
    let tag = player.tag_line.trim();
    if !game.is_empty() && !tag.is_empty() {
        return format!("{game}#{tag}");
    }
    if !game.is_empty() {
        return game.to_string();
    }
    let summoner = player.summoner_name.trim();
    if !summoner.is_empty() {
        return summoner.to_string();
    }
    String::new()
}

fn is_local(player: &FlowPlayer, local: &LocalPlayer) -> bool {
    if !local.puuid.is_empty() && player.puuid == local.puuid {
        return true;
    }
    if local.summoner_id > 0 && player.summoner_id == local.summoner_id {
        return true;
    }
    !local.internal_name.is_empty()
        && player
            .summoner_internal_name
            .eq_ignore_ascii_case(&local.internal_name)
}

fn team_side(on_one: bool, local_on_one: bool, local_on_two: bool) -> &'static str {
    if local_on_one {
        if on_one { "ally" } else { "enemy" }
    } else if local_on_two {
        if on_one { "enemy" } else { "ally" }
    } else if on_one {
        "blue"
    } else {
        "red"
    }
}

fn side_rank(side: &str) -> u8 {
    match side {
        "ally" => 0,
        "enemy" => 1,
        "blue" => 2,
        "red" => 3,
        _ => 4,
    }
}

fn lane_rank(id: &str) -> u8 {
    match id {
        "top" => 0,
        "jungle" => 1,
        "middle" => 2,
        "bottom" => 3,
        "utility" => 4,
        _ => 5,
    }
}

#[derive(serde::Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct FlowPlayer {
    #[serde(default)]
    puuid: String,
    #[serde(default)]
    summoner_id: i64,
    #[serde(default)]
    champion_id: i64,
    #[serde(default)]
    selected_position: String,
    #[serde(default)]
    spell1_id: i64,
    #[serde(default)]
    spell2_id: i64,
    #[serde(default)]
    summoner_name: String,
    #[serde(default)]
    summoner_internal_name: String,
    #[serde(default)]
    game_name: String,
    #[serde(default)]
    tag_line: String,
}

#[derive(serde::Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct FlowSelection {
    #[serde(default)]
    champion_id: i64,
    #[serde(default)]
    spell1_id: i64,
    #[serde(default)]
    spell2_id: i64,
    #[serde(default)]
    summoner_internal_name: String,
    #[serde(default)]
    puuid: String,
}

fn lane_opponent<'a>(me: &Player, enemies: &'a [Player]) -> Option<&'a Player> {
    let lane = lane_of(&me.assigned_position)?;
    enemies.iter().find(|player| {
        lane_of(&player.assigned_position).is_some_and(|theirs| theirs.id == lane.id)
    })
}

fn champion_view(player: &Player, names: &ChampionNames) -> Option<ChampionView> {
    let (id, locked) = if player.champion_id > 0 {
        (player.champion_id, true)
    } else if player.champion_pick_intent > 0 {
        (player.champion_pick_intent, false)
    } else {
        return None;
    };
    let name = names
        .get(&id)
        .cloned()
        .unwrap_or_else(|| format!("#{id}"));
    Some(ChampionView { id, name, locked })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names() -> ChampionNames {
        HashMap::from([(103, "아리".to_string()), (238, "제드".to_string())])
    }

    fn session() -> Value {
        serde_json::json!({
            "localPlayerCellId": 1,
            "myTeam": [
                {"cellId": 0, "championId": 86, "championPickIntent": 0, "assignedPosition": "top"},
                {"cellId": 1, "championId": 0, "championPickIntent": 103, "assignedPosition": "MIDDLE"}
            ],
            "theirTeam": [
                {"cellId": 5, "championId": 238, "championPickIntent": 0, "assignedPosition": "middle"},
                {"cellId": 6, "championId": 122, "championPickIntent": 0, "assignedPosition": "top"}
            ]
        })
    }

    #[test]
    fn reads_my_lane_and_the_same_lane_opponent() {
        let snapshot = snapshot_from_session(&session(), &names()).unwrap();
        assert_eq!(snapshot.phase, Phase::InChampSelect);
        assert_eq!(snapshot.lane.unwrap().label, "미드");
        assert_eq!(
            snapshot.me.unwrap(),
            ChampionView {
                id: 103,
                name: "아리".to_string(),
                locked: false
            }
        );
        assert_eq!(
            snapshot.opponent.unwrap(),
            ChampionView {
                id: 238,
                name: "제드".to_string(),
                locked: true
            }
        );
    }

    #[test]
    fn prefers_a_locked_champion_over_the_hover() {
        let mut value = session();
        value["myTeam"][1]["championId"] = serde_json::json!(238);
        let snapshot = snapshot_from_session(&value, &names()).unwrap();
        let me = snapshot.me.unwrap();
        assert_eq!(me.id, 238);
        assert!(me.locked);
    }

    #[test]
    fn hides_the_opponent_until_the_lane_is_known() {
        let mut value = session();
        value["myTeam"][1]["assignedPosition"] = serde_json::json!("");
        let snapshot = snapshot_from_session(&value, &names()).unwrap();
        assert!(snapshot.lane.is_none());
        assert!(snapshot.opponent.is_none());
        assert!(snapshot.me.is_some());
    }

    #[test]
    fn leaves_an_empty_slot_blank() {
        let mut value = session();
        value["theirTeam"][0]["championId"] = serde_json::json!(0);
        value["theirTeam"][0]["championPickIntent"] = serde_json::json!(0);
        let snapshot = snapshot_from_session(&value, &names()).unwrap();
        assert!(snapshot.opponent.is_none());
    }

    #[test]
    fn uses_the_id_when_the_name_is_unknown() {
        let snapshot = snapshot_from_session(&session(), &HashMap::new()).unwrap();
        assert_eq!(snapshot.me.unwrap().name, "#103");
    }

    #[test]
    fn reads_a_champ_select_websocket_event() {
        let text = r#"[8,"OnJsonApiEvent",{"data":{"localPlayerCellId":1,"myTeam":[{"cellId":1,"championId":103,"assignedPosition":"utility"}],"theirTeam":[{"cellId":5,"championId":238,"assignedPosition":"support"}]},"eventType":"Update","uri":"/lol-champ-select/v1/session"}]"#;
        let LiveUpdate::Session(snapshot) = live_update(text, &names()) else {
            panic!("expected a session");
        };
        assert_eq!(snapshot.lane.unwrap().label, "서포터");
        assert!(snapshot.me.unwrap().locked);
    }

    #[test]
    fn treats_delete_as_leaving_champ_select() {
        let text = r#"[8,"OnJsonApiEvent",{"data":null,"eventType":"Delete","uri":"/lol-champ-select/v1/session"}]"#;
        assert_eq!(live_update(text, &names()), LiveUpdate::Left);
    }

    #[test]
    fn reads_a_gameflow_phase_event() {
        let text = r#"[8,"OnJsonApiEvent",{"data":"ChampSelect","eventType":"Update","uri":"/lol-gameflow/v1/gameflow-phase"}]"#;
        assert_eq!(
            live_update(text, &names()),
            LiveUpdate::Gameflow {
                phase: "ChampSelect".to_string(),
                queue_id: None,
                session: None,
            }
        );
    }

    #[test]
    fn reads_a_gameflow_session_event() {
        let text = r#"[8,"OnJsonApiEvent",{"data":{"phase":"Lobby","gameData":{"queue":{"id":3140}}},"eventType":"Update","uri":"/lol-gameflow/v1/session"}]"#;
        assert_eq!(
            live_update(text, &names()),
            LiveUpdate::Gameflow {
                phase: "Lobby".to_string(),
                queue_id: Some(3140),
                session: None,
            }
        );
    }

    #[test]
    fn ignores_unrelated_websocket_events() {
        let text = r#"[8,"OnJsonApiEvent",{"data":{},"eventType":"Update","uri":"/lol-summoner/v1/current-summoner"}]"#;
        assert_eq!(live_update(text, &names()), LiveUpdate::Ignore);
    }

    #[test]
    fn phase_serializes_as_a_string() {
        let json = serde_json::to_value(ChampSelectSnapshot::waiting()).unwrap();
        assert_eq!(json["phase"], "waitingForClient");
    }

    #[test]
    fn practice_lobby_says_the_game_has_not_started() {
        let mut last = None;
        let snapshot = view_for_client("Lobby", Some(3140), None, &mut last, Vec::new());
        assert_eq!(snapshot.phase, Phase::Connected);
        assert!(snapshot.note.contains("연습 도구"));
    }

    #[test]
    fn keeps_the_pick_after_the_game_starts() {
        let pick = snapshot_from_session(&session(), &names()).unwrap();
        let mut last = None;
        view_for_client("ChampSelect", Some(3140), Some(pick), &mut last, Vec::new());
        let snapshot = view_for_client("InProgress", Some(3140), None, &mut last, Vec::new());
        assert_eq!(snapshot.phase, Phase::InGame);
        assert_eq!(snapshot.me.unwrap().name, "아리");
        assert_eq!(snapshot.opponent.unwrap().name, "제드");
        assert_eq!(snapshot.lane.unwrap().label, "미드");
    }

    #[test]
    fn lists_locked_enemies_when_their_positions_are_blank() {
        let mut value = session();
        for player in value["theirTeam"].as_array_mut().unwrap() {
            player["assignedPosition"] = serde_json::json!("");
        }
        value["theirTeam"].as_array_mut().unwrap().push(serde_json::json!({
            "cellId": 7,
            "championId": 0,
            "championPickIntent": 0,
            "assignedPosition": ""
        }));
        let snapshot = snapshot_from_session(&value, &names()).unwrap();
        assert!(snapshot.opponent.is_none());
        assert_eq!(
            snapshot
                .enemies
                .iter()
                .map(|enemy| enemy.name.as_str())
                .collect::<Vec<_>>(),
            vec!["제드", "#122"]
        );
    }

    #[test]
    fn keeps_the_pick_when_the_session_closes_as_the_game_starts() {
        let pick = snapshot_from_session(&session(), &names()).unwrap();
        let mut last = None;
        view_for_client("ChampSelect", Some(3140), Some(pick), &mut last, Vec::new());
        let snapshot = view_for_client("ChampSelect", Some(3140), None, &mut last, Vec::new());
        assert_eq!(snapshot.phase, Phase::InChampSelect);
        assert_eq!(snapshot.me.unwrap().name, "아리");
    }

    #[test]
    fn keeps_real_champion_names() {
        let value = serde_json::json!([
            {"id": 0, "name": "없음"},
            {"id": 103, "name": "아리"}
        ]);
        let names = names_from_summary(&value);
        assert_eq!(names.get(&103).map(String::as_str), Some("아리"));
        assert!(!names.contains_key(&0));
    }

    #[test]
    fn reads_champions_spells_names_and_lanes_from_the_game() {
        let value = serde_json::json!({
            "phase": "InProgress",
            "gameData": {
                "teamOne": [
                    {
                        "puuid": "me",
                        "summonerId": 7,
                        "championId": 0,
                        "selectedPosition": "MIDDLE",
                        "spell1Id": 0,
                        "spell2Id": 0,
                        "summonerInternalName": "me",
                        "gameName": "나",
                        "tagLine": "KR1"
                    },
                    {
                        "puuid": "ally",
                        "championId": 0,
                        "selectedPosition": "TOP",
                        "summonerInternalName": "ally",
                        "gameName": "아군",
                        "tagLine": "KR1"
                    }
                ],
                "teamTwo": [
                    {
                        "puuid": "enemy",
                        "championId": 238,
                        "selectedPosition": "",
                        "spell1Id": 4,
                        "spell2Id": 14,
                        "summonerInternalName": "enemy",
                        "summonerName": "적#KR1"
                    }
                ],
                "playerChampionSelections": [
                    {"championId": 103, "spell1Id": 4, "spell2Id": 12, "summonerInternalName": "me"},
                    {"championId": 86, "spell1Id": 12, "spell2Id": 4, "summonerInternalName": "ally"}
                ]
            }
        });
        let aliases = HashMap::from([(103, "Ahri".to_string())]);
        let local = LocalPlayer {
            puuid: "me".to_string(),
            summoner_id: 0,
            internal_name: String::new(),
        };
        let players = players_from_gameflow(&value, &names(), &aliases, &local);
        assert_eq!(players.len(), 3);
        assert_eq!(players[0].side, "ally");
        assert_eq!(players[0].lane_label, "탑");
        assert_eq!(players[0].name, "아군#KR1");
        assert_eq!(players[0].champion_id, 86);
        assert_eq!((players[0].spell1_id, players[0].spell2_id), (12, 4));
        assert!(!players[0].me);
        assert!(players[1].me);
        assert_eq!(players[1].champion_name, "아리");
        assert_eq!(players[1].champion_alias, "Ahri");
        assert_eq!(players[1].lane_label, "미드");
        assert_eq!((players[1].spell1_id, players[1].spell2_id), (4, 12));
        assert_eq!(players[1].name, "나#KR1");
        assert_eq!(players[2].side, "enemy");
        assert_eq!(players[2].champion_name, "제드");
        assert_eq!(players[2].lane_id, "");
        assert_eq!(players[2].name, "적#KR1");
        assert_eq!((players[2].spell1_id, players[2].spell2_id), (4, 14));
    }

    #[test]
    fn puts_my_team_on_the_ally_side_when_i_am_on_team_two() {
        let value = serde_json::json!({
            "gameData": {
                "teamOne": [
                    {"puuid": "enemy", "championId": 238, "selectedPosition": "TOP", "gameName": "적", "tagLine": "KR1"}
                ],
                "teamTwo": [
                    {"puuid": "me", "championId": 103, "selectedPosition": "JUNGLE", "gameName": "나", "tagLine": "KR1"}
                ]
            }
        });
        let local = LocalPlayer {
            puuid: "me".to_string(),
            ..LocalPlayer::default()
        };
        let players = players_from_gameflow(&value, &names(), &HashMap::new(), &local);
        assert_eq!(players[0].side, "ally");
        assert_eq!(players[0].lane_label, "정글");
        assert!(players[0].me);
        assert_eq!(players[1].side, "enemy");
        assert_eq!(players[1].lane_label, "탑");
    }

    #[test]
    fn keeps_an_in_progress_session_for_the_roster() {
        let text = r#"[8,"OnJsonApiEvent",{"data":{"phase":"InProgress","gameData":{"queue":{"id":420},"teamOne":[]}},"eventType":"Update","uri":"/lol-gameflow/v1/session"}]"#;
        let LiveUpdate::Gameflow { phase, queue_id, session } = live_update(text, &names()) else {
            panic!("expected gameflow");
        };
        assert_eq!(phase, "InProgress");
        assert_eq!(queue_id, Some(420));
        assert!(session.is_some());
    }

    #[test]
    fn shows_the_roster_when_the_game_is_already_going() {
        let player = InGamePlayer {
            side: "ally".to_string(),
            me: true,
            champion_id: 103,
            champion_name: "아리".to_string(),
            champion_alias: "Ahri".to_string(),
            spell1_id: 4,
            spell2_id: 12,
            name: "나#KR1".to_string(),
            lane_id: "middle".to_string(),
            lane_label: "미드".to_string(),
            puuid: "me".to_string(),
            internal_name: String::new(),
            ..InGamePlayer::default()
        };
        let mut last = None;
        let snapshot = view_for_client(
            "InProgress",
            Some(420),
            None,
            &mut last,
            vec![player.clone()],
        );
        assert_eq!(snapshot.phase, Phase::InGame);
        assert_eq!(snapshot.players, vec![player]);
        let me = snapshot.me.unwrap();
        assert_eq!(me.name, "아리");
        assert!(me.locked);
        assert_eq!(snapshot.lane.unwrap().label, "미드");
    }

    #[test]
    fn rebuilds_the_champion_select_pick_from_a_live_game() {
        let mut players = vec![
            InGamePlayer {
                side: "ally".to_string(),
                me: true,
                champion_id: 0,
                champion_name: String::new(),
                champion_alias: "Jinx".to_string(),
                spell1_id: 6,
                spell2_id: 4,
                name: "나#KR1".to_string(),
                lane_id: "bottom".to_string(),
                lane_label: "원딜".to_string(),
                puuid: String::new(),
                internal_name: String::new(),
                ..InGamePlayer::default()
            },
            InGamePlayer {
                side: "enemy".to_string(),
                me: false,
                champion_id: 0,
                champion_name: "문도 박사".to_string(),
                champion_alias: "DrMundo".to_string(),
                spell1_id: 4,
                spell2_id: 12,
                name: "숨은탑#KR1".to_string(),
                lane_id: "top".to_string(),
                lane_label: "탑".to_string(),
                puuid: String::new(),
                internal_name: String::new(),
                ..InGamePlayer::default()
            },
        ];
        let names = HashMap::from([(222, "징크스".to_string()), (36, "문도 박사".to_string())]);
        let aliases = HashMap::from([(222, "Jinx".to_string()), (36, "DrMundo".to_string())]);
        assign_champion_ids(&mut players, &names, &aliases);
        let mut last = None;
        let snapshot = view_for_client("InProgress", Some(420), None, &mut last, players);
        assert_eq!(
            snapshot.me.unwrap(),
            ChampionView {
                id: 222,
                name: "징크스".to_string(),
                locked: true
            }
        );
        assert_eq!(snapshot.lane.unwrap().id, "bottom");
        assert_eq!(
            snapshot.enemies.iter().map(|enemy| enemy.name.as_str()).collect::<Vec<_>>(),
            vec!["문도 박사"]
        );
        assert!(snapshot.opponent.is_none());
    }

    #[test]
    fn keeps_a_champion_missing_from_the_team_list() {
        let value = serde_json::json!({
            "gameData": {
                "teamOne": [
                    {"puuid": "a", "championId": 82, "selectedPosition": "JUNGLE"},
                    {"puuid": "b", "championId": 131, "selectedPosition": "MIDDLE"},
                    {"puuid": "c", "championId": 895, "selectedPosition": "BOTTOM"},
                    {"puuid": "d", "championId": 80, "selectedPosition": "UTILITY"}
                ],
                "teamTwo": [
                    {"puuid": "me", "championId": 222, "selectedPosition": "BOTTOM"},
                    {"puuid": "e", "championId": 126, "selectedPosition": "TOP"},
                    {"puuid": "f", "championId": 904, "selectedPosition": "JUNGLE"},
                    {"puuid": "g", "championId": 103, "selectedPosition": "MIDDLE"},
                    {"puuid": "h", "championId": 53, "selectedPosition": "UTILITY"}
                ],
                "playerChampionSelections": [
                    {"championId": 36, "spell1Id": 4, "spell2Id": 12, "puuid": "hidden"}
                ]
            }
        });
        let names = HashMap::from([(36, "문도 박사".to_string())]);
        let aliases = HashMap::from([(36, "DrMundo".to_string())]);
        let local = LocalPlayer {
            puuid: "me".to_string(),
            ..LocalPlayer::default()
        };
        let players = players_from_gameflow(&value, &names, &aliases, &local);
        let mundo = players.iter().find(|player| player.champion_id == 36).unwrap();
        assert_eq!(mundo.side, "enemy");
        assert_eq!(mundo.lane_label, "탑");
        assert_eq!(mundo.champion_name, "문도 박사");
        assert_eq!(mundo.champion_alias, "DrMundo");
        assert_eq!((mundo.spell1_id, mundo.spell2_id), (4, 12));
        assert!(!mundo.me);
    }

    #[test]
    fn reads_a_player_the_team_list_omits_from_the_live_game() {
        let value = serde_json::json!([
            {
                "championName": "문도 박사",
                "rawChampionName": "game_character_displayname_DrMundo",
                "position": "TOP",
                "team": "ORDER",
                "riotId": "숨은탑#KR1",
                "summonerSpells": {
                    "summonerSpellOne": {"rawDisplayName": "GeneratedTip_SummonerSpell_SummonerFlash_DisplayName"},
                    "summonerSpellTwo": {"rawDisplayName": "GeneratedTip_SummonerSpell_SummonerTeleport_DisplayName"}
                }
            },
            {
                "championName": "징크스",
                "rawChampionName": "game_character_displayname_Jinx",
                "position": "BOTTOM",
                "team": "CHAOS",
                "riotId": "나#KR1",
                "summonerSpells": {
                    "summonerSpellOne": {"rawDisplayName": "GeneratedTip_SummonerSpell_SummonerHaste_DisplayName"},
                    "summonerSpellTwo": {"rawDisplayName": "GeneratedTip_SummonerSpell_SummonerFlashPerksHextechFlashtraptionV2_DisplayName"}
                }
            }
        ]);
        let players = players_from_live(&value, "나#KR1");
        assert_eq!(players.len(), 2);
        assert_eq!(players[0].side, "ally");
        assert!(players[0].me);
        assert_eq!(players[0].champion_alias, "Jinx");
        assert_eq!((players[0].spell1_id, players[0].spell2_id), (6, 4));
        assert_eq!(players[1].side, "enemy");
        assert_eq!(players[1].champion_name, "문도 박사");
        assert_eq!(players[1].lane_label, "탑");
        assert_eq!(players[1].name, "숨은탑#KR1");
        assert_eq!((players[1].spell1_id, players[1].spell2_id), (4, 12));
    }

    #[test]
    fn reads_solo_tier_division_and_lp() {
        let gold = solo_rank(&serde_json::json!({
            "tier": "GOLD",
            "division": "II",
            "leaguePoints": 47,
            "isProvisional": false
        }));
        assert_eq!(gold.tier, "GOLD");
        assert_eq!(gold.division, "2");
        assert_eq!(gold.league_points, Some(47));
        assert!(!gold.provisional);

        let master = solo_rank(&serde_json::json!({
            "tier": "MASTER",
            "division": "NA",
            "leaguePoints": 123
        }));
        assert_eq!(master.tier, "MASTER");
        assert_eq!(master.division, "");
        assert_eq!(master.league_points, Some(123));

        let challenger = solo_rank(&serde_json::json!({
            "tier": "CHALLENGER",
            "division": "I",
            "leaguePoints": 0
        }));
        assert_eq!(challenger.division, "");
        assert_eq!(challenger.league_points, Some(0));

        let placements = solo_rank(&serde_json::json!({
            "tier": "",
            "division": "",
            "leaguePoints": 0,
            "isProvisional": true
        }));
        assert_eq!(placements.tier, "");
        assert_eq!(placements.league_points, None);
        assert!(placements.provisional);

        let empty = solo_rank(&serde_json::json!({}));
        assert_eq!(empty, SoloRank::default());
    }
}
