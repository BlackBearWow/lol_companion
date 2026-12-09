use std::collections::HashMap;
use std::time::Duration;

use base64::Engine;
use futures_util::future::join_all;
use futures_util::{SinkExt, StreamExt};
use serde_json::{json, Value};
use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::header::{AUTHORIZATION, HeaderValue};
use tokio_tungstenite::tungstenite::Message;

use crate::champ_select::{
    aliases_from_summary, assign_champion_ids, live_update, names_from_summary,
    players_from_gameflow, players_from_live, snapshot_from_session, solo_rank, view_for_client,
    ChampionNames, ChampSelectSnapshot, InGamePlayer, LiveUpdate, LocalPlayer, SoloRank,
};
use crate::lockfile::Lockfile;
use crate::SnapshotStore;

const SESSION_PATH: &str = "/lol-champ-select/v1/session";
const GAMEFLOW_PATH: &str = "/lol-gameflow/v1/session";
const CHAMPION_SUMMARY_PATH: &str = "/lol-game-data/assets/v1/champion-summary.json";

pub async fn watch(app: AppHandle) {
    loop {
        let Some(lock) = Lockfile::read_default() else {
            publish(&app, ChampSelectSnapshot::waiting());
            tokio::time::sleep(Duration::from_secs(1)).await;
            continue;
        };

        let client = match LcuClient::new(&lock) {
            Ok(client) => client,
            Err(err) => {
                eprintln!("lcu client: {err}");
                publish(&app, ChampSelectSnapshot::waiting());
                tokio::time::sleep(Duration::from_secs(1)).await;
                continue;
            }
        };

        if !drive(&app, &client, &lock).await {
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    }
}

/// Keeps one client connection alive. Returns false when the API stops
/// answering, and true when the lockfile itself changed.
async fn drive(app: &AppHandle, client: &LcuClient, lock: &Lockfile) -> bool {
        let (names, aliases) = client.champion_catalog().await;

        loop {
            if lockfile_changed(lock) {
                return true;
            }

            let (tx, mut rx) = mpsc::channel(32);
            let ws_client = client.clone();
            let ws_names = names.clone();
            let ws = tauri::async_runtime::spawn(async move {
                ws_client.stream_champ_select(ws_names, tx).await;
            });

            let stay = session_loop(app, client, lock, &names, &aliases, &mut rx).await;
        ws.abort();
        if !stay {
            return false;
        }
        if lockfile_changed(lock) {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
}

/// Returns false when the client is gone. Returns true when the socket ended
/// or the lockfile changed, so the caller can reconnect or exit.
async fn session_loop(
    app: &AppHandle,
    client: &LcuClient,
    lock: &Lockfile,
    names: &ChampionNames,
    aliases: &HashMap<i64, String>,
    events: &mut mpsc::Receiver<LiveUpdate>,
) -> bool {
    let mut last_pick = None;
    let mut local = LocalPlayer::default();
    let mut names_by_puuid = HashMap::new();
    let mut ranks = RankBook::default();
    let Ok(mut flow) = publish_client(
        app,
        client,
        names,
        aliases,
        &mut last_pick,
        &mut local,
        &mut names_by_puuid,
        &mut ranks,
    )
    .await
    else {
        return false;
    };
    loop {
        if lockfile_changed(lock) {
            return true;
        }
        tokio::select! {
            biased;
            incoming = events.recv() => {
                match incoming {
                    Some(LiveUpdate::Session(snapshot)) => {
                        last_pick = Some(snapshot.clone());
                        if !matches!(flow.phase.as_str(), "GameStart" | "InProgress") {
                            publish(app, snapshot);
                        }
                    }
                    Some(LiveUpdate::Gameflow {
                        phase,
                        queue_id,
                        session,
                    }) => {
                        if let Some(id) = queue_id {
                            flow.queue_id = Some(id);
                        }
                        let entering = phase == "ChampSelect" && flow.phase != "ChampSelect";
                        let playing = matches!(phase.as_str(), "GameStart" | "InProgress");
                        flow.phase = phase;
                        if playing {
                            if let Some(session) = session {
                                flow.players = client
                                    .load_roster(
                                        &session,
                                        names,
                                        aliases,
                                        &mut local,
                                        &mut names_by_puuid,
                                        &mut ranks,
                                    )
                                    .await;
                            }
                        } else {
                            flow.players.clear();
                            ranks.clear();
                        }
                        if entering {
                            if last_pick.is_none() {
                                publish(
                                    app,
                                    view_for_client(
                                        "ChampSelect",
                                        flow.queue_id,
                                        None,
                                        &mut last_pick,
                                        Vec::new(),
                                    ),
                                );
                            }
                            match client.fetch_session(names).await {
                                Ok(LiveUpdate::Session(snapshot)) => {
                                    if events.is_empty() {
                                        last_pick = Some(snapshot.clone());
                                        publish(app, snapshot);
                                    }
                                }
                                Ok(_) => {}
                                Err(()) => return false,
                            }
                        } else if flow.phase != "ChampSelect" {
                            publish(
                                app,
                                view_for_client(
                                    &flow.phase,
                                    flow.queue_id,
                                    None,
                                    &mut last_pick,
                                    flow.players.clone(),
                                ),
                            );
                        }
                    }
                    Some(LiveUpdate::Left) => {
                        if flow.phase == "ChampSelect" {
                            match publish_client(
                                app,
                                client,
                                names,
                                aliases,
                                &mut last_pick,
                                &mut local,
                                &mut names_by_puuid,
                                &mut ranks,
                            )
                            .await
                            {
                                Ok(next) => flow = next,
                                Err(()) => return false,
                            }
                        }
                    }
                    Some(LiveUpdate::Ignore) => {}
                    None => return true,
                }
            }
            _ = tokio::time::sleep(Duration::from_secs(1)) => {
                match observe_client(
                    client,
                    names,
                    aliases,
                    &mut local,
                    &mut names_by_puuid,
                    &mut ranks,
                )
                .await
                {
                    Ok(observed) => {
                        if events.is_empty() {
                            flow = publish_observed(app, observed, &mut last_pick);
                        }
                    }
                    Err(()) => {
                        if events.is_empty() {
                            publish(app, ChampSelectSnapshot::waiting());
                            return false;
                        }
                    }
                }
            }
        }
    }
}

struct Observed {
    flow: Gameflow,
    select: Option<ChampSelectSnapshot>,
}

async fn observe_client(
    client: &LcuClient,
    names: &ChampionNames,
    aliases: &HashMap<i64, String>,
    local: &mut LocalPlayer,
    names_by_puuid: &mut HashMap<String, String>,
    ranks: &mut RankBook,
) -> Result<Observed, ()> {
    let flow = client
        .gameflow(names, aliases, local, names_by_puuid, ranks)
        .await?;
    let select = if flow.phase == "ChampSelect" {
        match client.fetch_session(names).await {
            Ok(LiveUpdate::Session(snapshot)) => Some(snapshot),
            Ok(_) => None,
            Err(()) => return Err(()),
        }
    } else {
        None
    };
    Ok(Observed { flow, select })
}

fn publish_observed(
    app: &AppHandle,
    observed: Observed,
    last_pick: &mut Option<ChampSelectSnapshot>,
) -> Gameflow {
    let Observed { flow, select } = observed;
    publish(
        app,
        view_for_client(
            &flow.phase,
            flow.queue_id,
            select,
            last_pick,
            flow.players.clone(),
        ),
    );
    flow
}

async fn publish_client(
    app: &AppHandle,
    client: &LcuClient,
    names: &ChampionNames,
    aliases: &HashMap<i64, String>,
    last_pick: &mut Option<ChampSelectSnapshot>,
    local: &mut LocalPlayer,
    names_by_puuid: &mut HashMap<String, String>,
    ranks: &mut RankBook,
) -> Result<Gameflow, ()> {
    match observe_client(client, names, aliases, local, names_by_puuid, ranks).await {
        Ok(observed) => Ok(publish_observed(app, observed, last_pick)),
        Err(()) => {
            publish(app, ChampSelectSnapshot::waiting());
            Err(())
        }
    }
}

fn publish(app: &AppHandle, snapshot: ChampSelectSnapshot) {
    let store = app.state::<SnapshotStore>();
    {
        let mut current = store.0.lock().expect("champ select snapshot");
        if *current == snapshot {
            return;
        }
        *current = snapshot.clone();
    }
    if let Err(err) = app.emit("champ-select", &snapshot) {
        eprintln!("champ select event: {err}");
    }
}

fn lockfile_changed(lock: &Lockfile) -> bool {
    Lockfile::read_default().as_ref() != Some(lock)
}

struct Gameflow {
    phase: String,
    queue_id: Option<i64>,
    players: Vec<InGamePlayer>,
}

#[derive(Default)]
struct RankBook {
    by_puuid: HashMap<String, SoloRank>,
    puuid_by_name: HashMap<String, String>,
}

impl RankBook {
    fn clear(&mut self) {
        self.by_puuid.clear();
        self.puuid_by_name.clear();
    }
}

#[derive(Clone)]
struct LcuClient {
    http: reqwest::Client,
    port: u16,
    password: String,
}

impl LcuClient {
    fn new(lock: &Lockfile) -> Result<Self, String> {
        let http = reqwest::Client::builder()
            .tls_danger_accept_invalid_certs(true)
            .connect_timeout(Duration::from_secs(2))
            .timeout(Duration::from_secs(4))
            .build()
            .map_err(|err| err.to_string())?;
        Ok(Self {
            http,
            port: lock.port(),
            password: lock.password().to_string(),
        })
    }

    async fn champion_catalog(&self) -> (ChampionNames, HashMap<i64, String>) {
        let Ok(response) = self.send(CHAMPION_SUMMARY_PATH).await else {
            return (ChampionNames::new(), HashMap::new());
        };
        if !response.status().is_success() {
            return (ChampionNames::new(), HashMap::new());
        }
        let Ok(value) = response.json().await else {
            return (ChampionNames::new(), HashMap::new());
        };
        (names_from_summary(&value), aliases_from_summary(&value))
    }

    async fn gameflow(
        &self,
        names: &ChampionNames,
        aliases: &HashMap<i64, String>,
        local: &mut LocalPlayer,
        names_by_puuid: &mut HashMap<String, String>,
        ranks: &mut RankBook,
    ) -> Result<Gameflow, ()> {
        let value = self.gameflow_session().await?;
        let Some(phase) = value.get("phase").and_then(|phase| phase.as_str()) else {
            return Err(());
        };
        let queue_id = value
            .pointer("/gameData/queue/id")
            .and_then(serde_json::Value::as_i64);
        let players = if matches!(phase, "GameStart" | "InProgress") {
            self.load_roster(&value, names, aliases, local, names_by_puuid, ranks)
                .await
        } else {
            ranks.clear();
            Vec::new()
        };
        Ok(Gameflow {
            phase: phase.to_string(),
            queue_id,
            players,
        })
    }

    async fn gameflow_session(&self) -> Result<Value, ()> {
        let response = self.send(GAMEFLOW_PATH).await.map_err(|_| ())?;
        if response.status().as_u16() != 200 {
            return Err(());
        }
        response.json().await.map_err(|_| ())
    }

    async fn load_roster(
        &self,
        value: &Value,
        names: &ChampionNames,
        aliases: &HashMap<i64, String>,
        local: &mut LocalPlayer,
        names_by_puuid: &mut HashMap<String, String>,
        ranks: &mut RankBook,
    ) -> Vec<InGamePlayer> {
        if let Some(mut players) = self.live_players().await {
            if !players.is_empty() {
                assign_champion_ids(&mut players, names, aliases);
                self.fill_ranks(&mut players, ranks).await;
                return players;
            }
        }
        if local.puuid.is_empty() {
            let fetched = self.local_player().await;
            if !fetched.puuid.is_empty() {
                *local = fetched;
            }
        }
        let mut players = players_from_gameflow(value, names, aliases, local);
        assign_champion_ids(&mut players, names, aliases);
        self.fill_names(&mut players, names_by_puuid).await;
        self.fill_ranks(&mut players, ranks).await;
        players
    }

    async fn live_players(&self) -> Option<Vec<InGamePlayer>> {
        let list = self.live_json("/liveclientdata/playerlist").await?;
        let active = self
            .live_json("/liveclientdata/activeplayer")
            .await
            .unwrap_or(Value::Null);
        let me = text_field(&active, "riotId");
        Some(players_from_live(&list, &me))
    }

    async fn live_json(&self, path: &str) -> Option<Value> {
        let response = self
            .http
            .get(format!("https://127.0.0.1:2999{path}"))
            .send()
            .await
            .ok()?;
        if !response.status().is_success() {
            return None;
        }
        response.json().await.ok()
    }

    async fn local_player(&self) -> LocalPlayer {
        let Ok(value) = self.get_json("/lol-summoner/v1/current-summoner").await else {
            return LocalPlayer::default();
        };
        LocalPlayer {
            puuid: text_field(&value, "puuid"),
            summoner_id: value.get("summonerId").and_then(Value::as_i64).unwrap_or(0),
            internal_name: text_field(&value, "internalName"),
        }
    }

    async fn fill_names(&self, players: &mut [InGamePlayer], names_by_puuid: &mut HashMap<String, String>) {
        for player in players {
            if !player.name.is_empty() {
                continue;
            }
            if player.puuid.is_empty() {
                player.name = player.internal_name.clone();
                continue;
            }
            if let Some(found) = names_by_puuid.get(&player.puuid) {
                if !found.is_empty() {
                    player.name = found.clone();
                }
                continue;
            }
            let mut found = self.lookup_name(&player.puuid).await;
            if found.is_empty() {
                found = player.internal_name.clone();
            }
            names_by_puuid.insert(player.puuid.clone(), found.clone());
            player.name = found;
        }
    }

    async fn lookup_name(&self, puuid: &str) -> String {
        let path = format!(
            "/lol-summoner/v1/summoners-by-puuid-cached/{}",
            path_segment(puuid)
        );
        let Ok(value) = self.get_json(&path).await else {
            return String::new();
        };
        let game = text_field(&value, "gameName");
        let tag = text_field(&value, "tagLine");
        if !game.is_empty() && !tag.is_empty() {
            return format!("{game}#{tag}");
        }
        if !game.is_empty() {
            return game;
        }
        let display = text_field(&value, "displayName");
        if !display.is_empty() {
            return display;
        }
        String::new()
    }

    async fn fill_ranks(&self, players: &mut [InGamePlayer], ranks: &mut RankBook) {
        let mut pending = Vec::new();
        for player in players.iter() {
            if !player.puuid.is_empty() {
                continue;
            }
            let Some((game, tag)) = riot_id(&player.name) else {
                continue;
            };
            let key = format!("{}#{}", game.to_lowercase(), tag.to_lowercase());
            if ranks.puuid_by_name.contains_key(&key) {
                continue;
            }
            pending.push((key, game.to_string(), tag.to_string()));
        }
        if !pending.is_empty() {
            let client = self.clone();
            let jobs = pending.into_iter().map(|(key, game, tag)| {
                let client = client.clone();
                async move {
                    let found = client.lookup_puuid(&game, &tag).await;
                    (key, found)
                }
            });
            for (key, found) in join_all(jobs).await {
                if let Ok(puuid) = found {
                    ranks.puuid_by_name.insert(key, puuid);
                }
            }
        }
        for player in players.iter_mut() {
            if !player.puuid.is_empty() {
                continue;
            }
            let Some((game, tag)) = riot_id(&player.name) else {
                continue;
            };
            let key = format!("{}#{}", game.to_lowercase(), tag.to_lowercase());
            if let Some(puuid) = ranks.puuid_by_name.get(&key) {
                if !puuid.is_empty() {
                    player.puuid = puuid.clone();
                }
            }
        }
        let mut missing = Vec::new();
        for player in players.iter() {
            if player.puuid.is_empty() || ranks.by_puuid.contains_key(&player.puuid) {
                continue;
            }
            if !missing.contains(&player.puuid) {
                missing.push(player.puuid.clone());
            }
        }
        if !missing.is_empty() {
            if let Some(found) = self.solo_ranks(&missing).await {
                for puuid in missing {
                    let rank = found.get(&puuid).cloned().unwrap_or_default();
                    ranks.by_puuid.insert(puuid, rank);
                }
            }
        }
        for player in players.iter_mut() {
            let Some(rank) = ranks.by_puuid.get(&player.puuid).cloned() else {
                continue;
            };
            player.tier = rank.tier;
            player.division = rank.division;
            player.league_points = rank.league_points;
            player.provisional = rank.provisional;
            player.rank_known = true;
        }
    }

    async fn lookup_puuid(&self, game: &str, tag: &str) -> Result<String, ()> {
        let path = format!(
            "/lol-summoner/v1/alias/lookup?gameName={}&tagLine={}",
            query_component(game),
            query_component(tag)
        );
        let response = self.send(&path).await.map_err(|_| ())?;
        match response.status().as_u16() {
            200 => {
                let value: Value = response.json().await.map_err(|_| ())?;
                Ok(text_field(&value, "puuid"))
            }
            400 | 404 => Ok(String::new()),
            _ => Err(()),
        }
    }

    async fn solo_ranks(&self, puuids: &[String]) -> Option<HashMap<String, SoloRank>> {
        let encoded = serde_json::to_string(puuids).ok()?;
        let path = format!(
            "/lol-ranked/v1/social-leaderboard-ranked-queue-stats-for-puuids?queueType=RANKED_SOLO_5x5&puuids={}",
            query_component(&encoded)
        );
        let value = self.get_json(&path).await.ok()?;
        let map = value.as_object()?;
        Some(
            map.iter()
                .map(|(puuid, entry)| (puuid.clone(), solo_rank(entry)))
                .collect(),
        )
    }

    async fn fetch_session(&self, names: &ChampionNames) -> Result<LiveUpdate, ()> {
        let response = self.send(SESSION_PATH).await.map_err(|_| ())?;
        match response.status().as_u16() {
            200 => {
                let Ok(value) = response.json().await else {
                    return Ok(LiveUpdate::Ignore);
                };
                Ok(match snapshot_from_session(&value, names) {
                    Some(snapshot) => LiveUpdate::Session(snapshot),
                    None => LiveUpdate::Ignore,
                })
            }
            404 => Ok(LiveUpdate::Left),
            _ => Err(()),
        }
    }

    async fn send(&self, path: &str) -> Result<reqwest::Response, reqwest::Error> {
        let token = base64::engine::general_purpose::STANDARD
            .encode(format!("riot:{}", self.password));
        self.http
            .get(format!("https://127.0.0.1:{}{path}", self.port))
            .header("authorization", format!("Basic {token}"))
            .send()
            .await
    }

    async fn stream_champ_select(&self, names: ChampionNames, tx: mpsc::Sender<LiveUpdate>) {
        let mut socket = match self.open_socket().await {
            Ok(socket) => socket,
            Err(err) => {
                eprintln!("lcu websocket: {err}");
                return;
            }
        };
        for message in [
            "[5,\"OnJsonApiEvent_lol-champ-select_v1_session\"]",
            "[5,\"OnJsonApiEvent_lol-gameflow_v1_session\"]",
            "[5,\"OnJsonApiEvent_lol-gameflow_v1_gameflow-phase\"]",
        ] {
            if let Err(err) = socket.send(Message::text(message)).await {
                eprintln!("lcu websocket subscribe: {err}");
                return;
            }
        }

        while let Some(message) = socket.next().await {
            let text = match message {
                Ok(Message::Text(text)) => text,
                Ok(Message::Close(_)) => break,
                Ok(_) => continue,
                Err(err) => {
                    eprintln!("lcu websocket read: {err}");
                    break;
                }
            };
            let update = live_update(text.as_ref(), &names);
            if matches!(update, LiveUpdate::Ignore) {
                continue;
            }
            if tx.send(update).await.is_err() {
                break;
            }
        }
    }

    async fn open_socket(
        &self,
    ) -> Result<
        tokio_tungstenite::WebSocketStream<
            tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
        >,
        String,
    > {
        let tls = native_tls::TlsConnector::builder()
            .danger_accept_invalid_certs(true)
            .build()
            .map_err(|err| err.to_string())?;
        let mut request = format!("wss://127.0.0.1:{}/", self.port)
            .into_client_request()
            .map_err(|err| err.to_string())?;
        let token = base64::engine::general_purpose::STANDARD
            .encode(format!("riot:{}", self.password));
        request.headers_mut().insert(
            AUTHORIZATION,
            HeaderValue::from_str(&format!("Basic {token}")).map_err(|err| err.to_string())?,
        );
        let (socket, _) = tokio_tungstenite::connect_async_tls_with_config(
            request,
            None,
            false,
            Some(tokio_tungstenite::Connector::NativeTls(tls)),
        )
        .await
        .map_err(|err| err.to_string())?;
        Ok(socket)
    }

    async fn exchange(
        &self,
        method: reqwest::Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<reqwest::Response, String> {
        let token = base64::engine::general_purpose::STANDARD
            .encode(format!("riot:{}", self.password));
        let mut request = self
            .http
            .request(method, format!("https://127.0.0.1:{}{path}", self.port))
            .header("authorization", format!("Basic {token}"));
        if let Some(body) = body {
            request = request.json(body);
        }
        request
            .send()
            .await
            .map_err(|_| "클라이언트에 연결하지 못했습니다.".to_string())
    }

    async fn get_json(&self, path: &str) -> Result<Value, String> {
        let response = self.exchange(reqwest::Method::GET, path, None).await?;
        if !response.status().is_success() {
            return Err("클라이언트 응답을 읽지 못했습니다.".to_string());
        }
        response
            .json()
            .await
            .map_err(|_| "클라이언트 응답을 읽지 못했습니다.".to_string())
    }

    async fn apply_spells(&self, spell1_id: i64, spell2_id: i64) -> Result<(), String> {
        let response = self
            .exchange(
                reqwest::Method::PATCH,
                "/lol-champ-select/v1/session/my-selection",
                Some(&json!({ "spell1Id": spell1_id, "spell2Id": spell2_id })),
            )
            .await?;
        if response.status().is_success() {
            Ok(())
        } else {
            Err("스펠을 넣지 못했습니다.".to_string())
        }
    }

    async fn apply_runes(
        &self,
        primary_style_id: i64,
        sub_style_id: i64,
        perk_ids: &[i64],
        lane: &str,
        champion: &str,
    ) -> Result<(), String> {
        let page_name = rune_page_name(lane, champion);
        let pages = self.get_json("/lol-perks/v1/pages").await?;
        let list = pages
            .as_array()
            .ok_or_else(|| "룬 페이지를 읽지 못했습니다.".to_string())?;
        let existing = list.iter().find(|page| {
            page.get("isEditable").and_then(Value::as_bool).unwrap_or(true)
                && page
                    .get("name")
                    .and_then(Value::as_str)
                    .is_some_and(is_companion_page)
        });
        let mut body = json!({
            "name": page_name,
            "primaryStyleId": primary_style_id,
            "subStyleId": sub_style_id,
            "selectedPerkIds": perk_ids,
            "current": true
        });
        let known_id = existing.and_then(|page| page.get("id").and_then(Value::as_i64));
        let response = if let Some(id) = known_id {
            body["id"] = json!(id);
            self.exchange(
                reqwest::Method::PUT,
                &format!("/lol-perks/v1/pages/{id}"),
                Some(&body),
            )
            .await?
        } else {
            self.exchange(reqwest::Method::POST, "/lol-perks/v1/pages", Some(&body))
                .await?
        };
        if !response.status().is_success() {
            return Err("룬 페이지를 적용하지 못했습니다.".to_string());
        }
        let saved_id = response
            .json::<Value>()
            .await
            .ok()
            .and_then(|page| page.get("id").and_then(Value::as_i64))
            .or(known_id);
        if let Some(id) = saved_id {
            let _ = self
                .exchange(
                    reqwest::Method::PUT,
                    "/lol-perks/v1/currentpage",
                    Some(&json!(id)),
                )
                .await;
        }
        Ok(())
    }
}

fn text_field(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string()
}

fn riot_id(name: &str) -> Option<(&str, &str)> {
    let name = name.trim();
    let (game, tag) = name.rsplit_once('#')?;
    let game = game.trim();
    let tag = tag.trim();
    if game.is_empty() || tag.is_empty() {
        None
    } else {
        Some((game, tag))
    }
}

fn query_component(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

fn path_segment(value: &str) -> String {
    let mut out = String::new();
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

fn connected() -> Result<LcuClient, String> {
    let lock = Lockfile::read_default().ok_or("롤 클라이언트가 꺼져 있습니다.")?;
    LcuClient::new(&lock).map_err(|_| "클라이언트에 연결하지 못했습니다.".to_string())
}

pub fn rune_page_name(lane: &str, champion: &str) -> String {
    let mut name = String::from("LoL 컴패니언");
    if let Some(lane) = short_lane(lane) {
        name.push(' ');
        name.push_str(lane);
    }
    let champion = champion.trim();
    if !champion.is_empty() {
        name.push(' ');
        name.push_str(champion);
    }
    name.chars().take(25).collect::<String>().trim_end().to_string()
}

fn short_lane(lane: &str) -> Option<&'static str> {
    match lane.trim().to_ascii_lowercase().as_str() {
        "top" => Some("탑"),
        "jungle" => Some("정글"),
        "middle" | "mid" => Some("미드"),
        "bottom" | "bot" | "adc" => Some("원딜"),
        "utility" | "support" => Some("서폿"),
        _ => None,
    }
}

fn is_companion_page(name: &str) -> bool {
    name == "LoL 컴패니언" || name.starts_with("LoL 컴패니언 ")
}

pub async fn apply_loadout(
    spell1_id: i64,
    spell2_id: i64,
    primary_style_id: i64,
    sub_style_id: i64,
    perk_ids: Vec<i64>,
    lane: &str,
    champion: &str,
) -> Result<(), String> {
    if spell1_id <= 0
        || spell2_id <= 0
        || primary_style_id <= 0
        || sub_style_id <= 0
        || perk_ids.len() != 9
        || perk_ids.iter().any(|id| *id <= 0)
    {
        return Err("적용할 빌드를 확인하지 못했습니다.".to_string());
    }
    let client = connected()?;
    let spells = client.apply_spells(spell1_id, spell2_id).await;
    let runes = client
        .apply_runes(primary_style_id, sub_style_id, &perk_ids, lane, champion)
        .await;
    match (spells, runes) {
        (Ok(()), Ok(())) => Ok(()),
        (Err(spell_error), Ok(())) => {
            Err(format!("룬은 적용했습니다. {spell_error}"))
        }
        (Ok(()), Err(rune_error)) => Err(format!("스펠은 적용했습니다. {rune_error}")),
        (Err(spell_error), Err(rune_error)) => Err(format!("{spell_error} {rune_error}")),
    }
}

pub async fn hover_champion(champion_id: i64) -> Result<(), String> {
    if champion_id <= 0 {
        return Err("챔피언을 확인하지 못했습니다.".to_string());
    }
    let client = connected()?;
    let session = client
        .get_json(SESSION_PATH)
        .await
        .map_err(|_| "챔피언 선택이 아닙니다.".to_string())?;
    let action = local_pick_action(&session).ok_or("지금 챔피언을 고를 수 없습니다.")?;
    let response = client
        .exchange(
            reqwest::Method::PATCH,
            &format!("/lol-champ-select/v1/session/actions/{action}"),
            Some(&json!({ "championId": champion_id })),
        )
        .await?;
    if response.status().is_success() {
        Ok(())
    } else {
        Err("챔피언을 고르지 못했습니다.".to_string())
    }
}

fn local_pick_action(session: &Value) -> Option<i64> {
    let cell = session.get("localPlayerCellId").and_then(Value::as_i64)?;
    let mut fallback = None;
    for group in session.get("actions").and_then(Value::as_array)? {
        let Some(actions) = group.as_array() else {
            continue;
        };
        for action in actions {
            if action.get("actorCellId").and_then(Value::as_i64) != Some(cell) {
                continue;
            }
            if action.get("type").and_then(Value::as_str) != Some("pick") {
                continue;
            }
            if action.get("completed").and_then(Value::as_bool).unwrap_or(false) {
                continue;
            }
            let id = action.get("id").and_then(Value::as_i64)?;
            if action
                .get("isInProgress")
                .and_then(Value::as_bool)
                .unwrap_or(false)
            {
                return Some(id);
            }
            fallback.get_or_insert(id);
        }
    }
    fallback
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_the_pick_that_is_in_progress() {
        let session = serde_json::json!({
            "localPlayerCellId": 1,
            "actions": [
                [
                    {"id": 2, "actorCellId": 1, "type": "pick", "completed": true, "isInProgress": false},
                    {"id": 8, "actorCellId": 1, "type": "pick", "completed": false, "isInProgress": false}
                ],
                [
                    {"id": 9, "actorCellId": 1, "type": "pick", "completed": false, "isInProgress": true}
                ]
            ]
        });
        assert_eq!(local_pick_action(&session), Some(9));
    }

    #[test]
    fn names_the_rune_page_with_the_lane_and_champion() {
        assert_eq!(rune_page_name("support", "레오나"), "LoL 컴패니언 서폿 레오나");
        assert_eq!(rune_page_name("utility", "레오나"), "LoL 컴패니언 서폿 레오나");
        assert_eq!(rune_page_name("mid", "아우렐리온 솔"), "LoL 컴패니언 미드 아우렐리온 솔");
        assert_eq!(rune_page_name("adc", "직스"), "LoL 컴패니언 원딜 직스");
        assert!(is_companion_page("LoL 컴패니언"));
        assert!(is_companion_page("LoL 컴패니언 서폿 레오나"));
        assert!(!is_companion_page("정밀"));
    }
}
