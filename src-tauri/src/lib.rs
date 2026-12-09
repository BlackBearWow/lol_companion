mod build;
mod champ_select;
mod lcu;
mod lockfile;
mod opgg;

use std::collections::HashMap;
use std::sync::Mutex;

use build::{ChampionBuild, ChampionDetail};
use champ_select::ChampSelectSnapshot;
use opgg::{AnalysisQuery, ChampionAnalysis, ChampionGameLengths, GameLengthBar};
use tauri::State;

struct SnapshotStore(Mutex<ChampSelectSnapshot>);
struct AnalysisStore(Mutex<HashMap<String, ChampionAnalysis>>);
struct GameLengthStore(Mutex<HashMap<String, Vec<GameLengthBar>>>);
struct BuildStore(Mutex<HashMap<String, ChampionBuild>>);
struct DetailStore(Mutex<HashMap<String, ChampionDetail>>);

#[tauri::command]
fn champ_select_snapshot(state: State<'_, SnapshotStore>) -> ChampSelectSnapshot {
    state.0.lock().expect("champ select snapshot").clone()
}

#[tauri::command]
async fn ranked_champion_analysis(
    state: State<'_, AnalysisStore>,
    region: String,
    tier: String,
    patch: String,
) -> Result<ChampionAnalysis, String> {
    let query = AnalysisQuery {
        region,
        tier,
        patch,
    };
    let requested = format!("{}|{}|{}", query.region, query.tier, query.patch);
    if let Some(cached) = state.0.lock().expect("champion analysis").get(&requested) {
        return Ok(cached.clone());
    }
    let analysis = opgg::ranked_lane_meta(&query).await?;
    let resolved = format!(
        "{}|{}|{}",
        analysis.region, analysis.tier, analysis.patch
    );
    let mut store = state.0.lock().expect("champion analysis");
    store.insert(resolved, analysis.clone());
    store.insert(requested, analysis.clone());
    Ok(analysis)
}

#[tauri::command]
async fn lane_game_lengths(
    state: State<'_, GameLengthStore>,
    region: String,
    tier: String,
    patch: String,
    position: String,
    champions: Vec<String>,
) -> Result<Vec<ChampionGameLengths>, String> {
    let query = AnalysisQuery {
        region,
        tier,
        patch,
    };
    let mut ready = Vec::new();
    let mut missing = Vec::new();
    {
        let cache = state.0.lock().expect("game lengths");
        for key in champions {
            let id = format!(
                "{}|{}|{}|{position}|{key}",
                query.region, query.tier, query.patch
            );
            if let Some(game_lengths) = cache.get(&id) {
                ready.push(ChampionGameLengths {
                    key,
                    game_lengths: game_lengths.clone(),
                });
            } else {
                missing.push(key);
            }
        }
    }
    if missing.is_empty() {
        return Ok(ready);
    }
    let fetched = opgg::lane_game_lengths(&query, &position, &missing).await?;
    let mut cache = state.0.lock().expect("game lengths");
    for item in &fetched {
        if !item.game_lengths.is_empty() {
            let id = format!(
                "{}|{}|{}|{position}|{}",
                query.region, query.tier, query.patch, item.key
            );
            cache.insert(id, item.game_lengths.clone());
        }
    }
    ready.extend(fetched);
    Ok(ready)
}

#[tauri::command]
async fn champion_build(
    state: State<'_, BuildStore>,
    region: String,
    tier: String,
    patch: String,
    champion_id: i64,
    position: String,
    other_id: i64,
) -> Result<ChampionBuild, String> {
    let query = opgg::checked_query(&region, &tier, &patch)?;
    let position = build::api_position(&position)?.to_string();
    let requested = format!(
        "{}|{}|{}|{position}|{champion_id}|{other_id}",
        query.region, query.tier, query.patch
    );
    if let Some(cached) = state.0.lock().expect("champion build").get(&requested) {
        return Ok(cached.clone());
    }
    let build = build::champion_build(
        &query.region,
        &query.tier,
        &query.patch,
        champion_id,
        &position,
        other_id,
    )
    .await?;
    let resolved = format!(
        "{}|{}|{}|{}|{}|{other_id}",
        build.region, build.tier, build.patch, build.position, build.champion.id
    );
    let mut store = state.0.lock().expect("champion build");
    store.insert(resolved, build.clone());
    store.insert(requested, build.clone());
    Ok(build)
}

#[tauri::command]
async fn champion_detail(
    state: State<'_, DetailStore>,
    region: String,
    tier: String,
    patch: String,
    champion_key: String,
    position: String,
) -> Result<ChampionDetail, String> {
    let query = opgg::checked_query(&region, &tier, &patch)?;
    let position = build::api_position(&position)?.to_string();
    let requested = format!(
        "{}|{}|{}|{position}|{champion_key}",
        query.region, query.tier, query.patch
    );
    if let Some(cached) = state.0.lock().expect("champion detail").get(&requested) {
        return Ok(cached.clone());
    }
    let detail = build::champion_detail(
        &query.region,
        &query.tier,
        &query.patch,
        &champion_key,
        &position,
    )
    .await?;
    let resolved = format!(
        "{}|{}|{}|{}|{champion_key}",
        detail.region, detail.tier, detail.patch, detail.position
    );
    let mut store = state.0.lock().expect("champion detail");
    store.insert(resolved, detail.clone());
    store.insert(requested, detail.clone());
    Ok(detail)
}

#[tauri::command]
async fn champion_detail_by_id(
    state: State<'_, DetailStore>,
    region: String,
    tier: String,
    patch: String,
    champion_id: i64,
    position: String,
) -> Result<ChampionDetail, String> {
    let query = opgg::checked_query(&region, &tier, &patch)?;
    let position = build::api_position(&position)?.to_string();
    let requested = format!(
        "{}|{}|{}|{position}|id:{champion_id}",
        query.region, query.tier, query.patch
    );
    if let Some(cached) = state.0.lock().expect("champion detail").get(&requested) {
        return Ok(cached.clone());
    }
    let champion_key = build::champion_key_for(&query.patch, champion_id).await?;
    let by_key = format!(
        "{}|{}|{}|{position}|{champion_key}",
        query.region, query.tier, query.patch
    );
    let cached = state
        .0
        .lock()
        .expect("champion detail")
        .get(&by_key)
        .cloned();
    if let Some(cached) = cached {
        state
            .0
            .lock()
            .expect("champion detail")
            .insert(requested, cached.clone());
        return Ok(cached);
    }
    let detail = build::champion_detail(
        &query.region,
        &query.tier,
        &query.patch,
        &champion_key,
        &position,
    )
    .await?;
    let resolved = format!(
        "{}|{}|{}|{}|{champion_key}",
        detail.region, detail.tier, detail.patch, detail.position
    );
    let mut store = state.0.lock().expect("champion detail");
    store.insert(resolved, detail.clone());
    store.insert(by_key, detail.clone());
    store.insert(requested, detail.clone());
    Ok(detail)
}

#[tauri::command]
async fn apply_loadout(
    spell1_id: i64,
    spell2_id: i64,
    primary_style_id: i64,
    sub_style_id: i64,
    perk_ids: Vec<i64>,
    lane: String,
    champion: String,
) -> Result<(), String> {
    lcu::apply_loadout(
        spell1_id,
        spell2_id,
        primary_style_id,
        sub_style_id,
        perk_ids,
        &lane,
        &champion,
    )
    .await
}

#[tauri::command]
async fn hover_champion(champion_id: i64) -> Result<(), String> {
    lcu::hover_champion(champion_id).await
}

#[tauri::command]
fn open_deeplol(url: String) -> Result<(), String> {
    if !deeplol_ingame_url(&url) {
        return Err("DeepLOL 주소를 확인하지 못했습니다.".to_string());
    }
    opener::open(&url).map_err(|_| "브라우저를 열지 못했습니다.".to_string())
}

fn deeplol_ingame_url(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://www.deeplol.gg/summoner/") else {
        return false;
    };
    let Some(rest) = rest.strip_suffix("/ingame") else {
        return false;
    };
    let Some((region, slug)) = rest.split_once('/') else {
        return false;
    };
    !region.is_empty()
        && region.bytes().all(|byte| byte.is_ascii_alphanumeric())
        && !slug.is_empty()
        && !rest[region.len() + 1..].contains('/')
        && encoded_slug(slug)
}

fn encoded_slug(slug: &str) -> bool {
    if slug.contains("..") {
        return false;
    }
    let bytes = slug.as_bytes();
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => index += 1,
            b'%'
                if index + 2 < bytes.len()
                    && bytes[index + 1].is_ascii_hexdigit()
                    && bytes[index + 2].is_ascii_hexdigit() =>
            {
                index += 3;
            }
            _ => return false,
        }
    }
    true
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(SnapshotStore(Mutex::new(ChampSelectSnapshot::waiting())))
        .manage(AnalysisStore(Mutex::new(HashMap::new())))
        .manage(GameLengthStore(Mutex::new(HashMap::new())))
        .manage(BuildStore(Mutex::new(HashMap::new())))
        .manage(DetailStore(Mutex::new(HashMap::new())))
        .invoke_handler(tauri::generate_handler![
            champ_select_snapshot,
            ranked_champion_analysis,
            lane_game_lengths,
            champion_build,
            champion_detail,
            champion_detail_by_id,
            apply_loadout,
            hover_champion,
            open_deeplol
        ])
        .setup(|app| {
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                lcu::watch(handle).await;
            });
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::deeplol_ingame_url;

    #[test]
    fn accepts_a_deeplol_ingame_page() {
        assert!(deeplol_ingame_url(
            "https://www.deeplol.gg/summoner/kr/%EB%AC%B4%EB%A6%BC%EC%84%B8%EA%B0%80-KR1/ingame"
        ));
    }

    #[test]
    fn rejects_other_pages() {
        assert!(!deeplol_ingame_url(
            "https://www.deeplol.gg/summoner/kr/%EB%AC%B4%EB%A6%BC%EC%84%B8%EA%B0%80-KR1"
        ));
        assert!(!deeplol_ingame_url(
            "https://example.com/summoner/kr/%EB%AC%B4%EB%A6%BC%EC%84%B8%EA%B0%80-KR1/ingame"
        ));
        assert!(!deeplol_ingame_url(
            "https://www.deeplol.gg/summoner/kr/name-KR1/ingame?x=1"
        ));
        assert!(!deeplol_ingame_url(
            "https://www.deeplol.gg/summoner/kr/../ingame"
        ));
    }
}
