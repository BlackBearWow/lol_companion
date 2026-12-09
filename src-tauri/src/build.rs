use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use serde::Serialize;
use serde_json::Value;

use crate::opgg::{self, portrait_url};

const PAGE_NAME: &str = "https://ddragon.leagueoflegends.com";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChampionBuild {
    pub region: String,
    pub tier: String,
    pub patch: String,
    pub position: String,
    pub champion: ChampionFace,
    pub other: Option<ChampionFace>,
    pub spells: Vec<SpellPair>,
    pub skill: Option<SkillPlan>,
    pub starter: Vec<ItemStack>,
    pub boots: Vec<ItemStack>,
    pub support_item: Option<ItemStack>,
    pub core: Option<ItemPlan>,
    pub rune: Option<RuneLoadout>,
    pub matchups: Vec<Matchup>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChampionFace {
    pub id: i64,
    pub name: String,
    pub image_url: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpellPair {
    pub spells: Vec<Icon>,
    pub spell1_id: i64,
    pub spell2_id: i64,
    pub win_rate: f64,
    pub pick_rate: f64,
    pub games: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Icon {
    pub id: i64,
    pub name: String,
    pub image_url: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemStat {
    pub label: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemStack {
    pub id: i64,
    pub name: String,
    pub image_url: String,
    pub count: i64,
    pub gold: i64,
    pub stats: Vec<ItemStat>,
    pub effect: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RankedItem {
    pub item: ItemStack,
    pub win_rate: f64,
    pub games: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemPlan {
    pub items: Vec<ItemStack>,
    pub win_rate: f64,
    pub pick_rate: f64,
    pub games: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillTip {
    pub letter: String,
    pub name: String,
    pub image_url: String,
    pub description: String,
    pub cost: String,
    pub cooldown: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkillPlan {
    pub priority: Vec<String>,
    pub order: Vec<String>,
    pub win_rate: f64,
    pub pick_rate: f64,
    pub games: i64,
    pub skills: Vec<SkillTip>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuneLoadout {
    pub primary_style_id: i64,
    pub sub_style_id: i64,
    pub primary_name: String,
    pub sub_name: String,
    pub perks: Vec<Icon>,
    pub shards: Vec<Icon>,
    pub perk_ids: Vec<i64>,
    pub win_rate: f64,
    pub pick_rate: f64,
    pub games: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunePick {
    pub id: i64,
    pub name: String,
    pub image_url: String,
    pub selected: bool,
    pub description: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunePage {
    pub primary_style_id: i64,
    pub sub_style_id: i64,
    pub primary_name: String,
    pub sub_name: String,
    pub primary_icon: String,
    pub sub_icon: String,
    pub win_rate: f64,
    pub pick_rate: f64,
    pub games: i64,
    pub perk_ids: Vec<i64>,
    pub primary_rows: Vec<Vec<RunePick>>,
    pub secondary_rows: Vec<Vec<RunePick>>,
    pub shard_rows: Vec<Vec<RunePick>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Matchup {
    pub id: i64,
    pub name: String,
    pub image_url: String,
    pub win_rate: f64,
    pub games: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChampionDetail {
    pub region: String,
    pub tier: String,
    pub patch: String,
    pub position: String,
    pub champion: ChampionFace,
    pub spells: Vec<SpellPair>,
    pub skill: Option<SkillPlan>,
    pub runes: Vec<RunePage>,
    pub starters: Vec<ItemPlan>,
    pub boots: Vec<ItemPlan>,
    pub cores: Vec<ItemPlan>,
    pub fourth_items: Vec<RankedItem>,
    pub fifth_items: Vec<RankedItem>,
    pub matchups: Vec<Matchup>,
}

pub fn api_position(value: &str) -> Result<&'static str, String> {
    match value.trim().to_ascii_lowercase().as_str() {
        "top" => Ok("top"),
        "jungle" => Ok("jungle"),
        "middle" | "mid" => Ok("mid"),
        "bottom" | "bot" | "adc" => Ok("adc"),
        "utility" | "support" => Ok("support"),
        _ => Err("라인을 확인하지 못했습니다.".to_string()),
    }
}

pub async fn champion_build(
    region: &str,
    tier: &str,
    patch: &str,
    champion_id: i64,
    position: &str,
    other_id: i64,
) -> Result<ChampionBuild, String> {
    if champion_id <= 0 {
        return Err("챔피언을 확인하지 못했습니다.".to_string());
    }
    let position = api_position(position)?;
    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .user_agent(opgg::CLIENT_APP)
        .build()
        .map_err(|_| "빌드를 불러오지 못했습니다.".to_string())?;
    let preliminary = catalog_for(&http, patch).await?;
    let Some(face) = preliminary.champions.get(&champion_id) else {
        return Err("챔피언 정보를 찾지 못했습니다.".to_string());
    };
    let mut url = format!(
        "https://lol-api-champion.op.gg/api/{region}/champions/ranked/{}/{}?tier={tier}&hl=ko_KR",
        face.key.to_ascii_lowercase(),
        position
    );
    if !patch.is_empty() {
        url.push_str("&version=");
        url.push_str(patch);
    }
    let text = match http
        .get(url)
        .header("accept", "application/json")
        .send()
        .await
    {
        Ok(response) if response.status().is_success() => response
            .text()
            .await
            .map_err(|_| "빌드를 불러오지 못했습니다.".to_string())?,
        _ => return Err("빌드를 불러오지 못했습니다.".to_string()),
    };
    let value: Value =
        serde_json::from_str(&text).map_err(|_| "빌드 응답을 읽지 못했습니다.".to_string())?;
    let resolved = value
        .pointer("/meta/version")
        .and_then(Value::as_str)
        .filter(|version| !version.is_empty())
        .unwrap_or(patch);
    let catalog = if resolved == preliminary.patch {
        preliminary
    } else {
        catalog_for(&http, resolved).await?
    };
    let mut build = build_from_value(&value, region, tier, resolved, position, champion_id, &catalog)?;
    if let Some(skill) = build.skill.as_mut() {
        skill.skills = champion_skills(&http, &catalog, champion_id).await;
    }
    if other_id > 0 && other_id != champion_id {
        build.other = catalog.champions.get(&other_id).map(|info| info.face.clone());
    }
    Ok(build)
}

pub async fn champion_detail(
    region: &str,
    tier: &str,
    patch: &str,
    champion_key: &str,
    position: &str,
) -> Result<ChampionDetail, String> {
    if !known_champion_key(champion_key) {
        return Err("챔피언을 확인하지 못했습니다.".to_string());
    }
    let position = api_position(position)?;
    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .user_agent(opgg::CLIENT_APP)
        .build()
        .map_err(|_| "빌드를 불러오지 못했습니다.".to_string())?;
    let preliminary = catalog_for(&http, patch).await?;
    let slug = champion_by_key(&preliminary, champion_key)
        .map(|info| info.key.to_ascii_lowercase())
        .ok_or_else(|| "챔피언 정보를 찾지 못했습니다.".to_string())?;
    let mut url = format!(
        "https://lol-api-champion.op.gg/api/{region}/champions/ranked/{slug}/{position}?tier={tier}&hl=ko_KR"
    );
    if !patch.is_empty() {
        url.push_str("&version=");
        url.push_str(patch);
    }
    let text = match http.get(url).header("accept", "application/json").send().await {
        Ok(response) if response.status().is_success() => response
            .text()
            .await
            .map_err(|_| "빌드를 불러오지 못했습니다.".to_string())?,
        _ => return Err("빌드를 불러오지 못했습니다.".to_string()),
    };
    let value: Value =
        serde_json::from_str(&text).map_err(|_| "빌드 응답을 읽지 못했습니다.".to_string())?;
    let resolved = value
        .pointer("/meta/version")
        .and_then(Value::as_str)
        .filter(|version| !version.is_empty())
        .unwrap_or(patch);
    let catalog = if resolved == preliminary.patch {
        preliminary
    } else {
        catalog_for(&http, resolved).await?
    };
    let champion_id = champion_by_key(&catalog, champion_key)
        .map(|info| info.face.id)
        .ok_or_else(|| "챔피언 정보를 찾지 못했습니다.".to_string())?;
    let mut detail = detail_from_value(
        &value,
        region,
        tier,
        resolved,
        position,
        champion_id,
        &catalog,
    )?;
    if let Some(skill) = detail.skill.as_mut() {
        skill.skills = champion_skills(&http, &catalog, champion_id).await;
    }
    let markdown = build_markdown(&http, &slug, position, region, tier, &detail.patch).await;
    detail.fourth_items = slot_items(&markdown, "네번째 아이템", &catalog);
    detail.fifth_items = slot_items(&markdown, "다섯번째 아이템", &catalog);
    Ok(detail)
}

async fn build_markdown(
    http: &reqwest::Client,
    slug: &str,
    position: &str,
    region: &str,
    tier: &str,
    patch: &str,
) -> String {
    let mut url = format!(
        "https://op.gg/ko/lol/champions/{slug}/build/{position}.md?region={region}&tier={tier}"
    );
    if !patch.is_empty() {
        url.push_str("&patch=");
        url.push_str(patch);
    }
    match http
        .get(url)
        .header("accept", "text/markdown,text/plain")
        .send()
        .await
    {
        Ok(response) if response.status().is_success() => response.text().await.unwrap_or_default(),
        _ => String::new(),
    }
}

fn slot_items(markdown: &str, heading: &str, catalog: &Catalog) -> Vec<RankedItem> {
    let Some(section) = markdown_section(markdown, heading) else {
        return Vec::new();
    };
    let names = items_by_name(catalog);
    section
        .lines()
        .filter_map(|line| ranked_row(line, heading, &names, catalog))
        .collect()
}

fn markdown_section<'a>(markdown: &'a str, heading: &str) -> Option<&'a str> {
    let marker = format!("## {heading}");
    let start = markdown.find(&marker)? + marker.len();
    let rest = &markdown[start..];
    let end = rest.find("\n## ").unwrap_or(rest.len());
    Some(&rest[..end])
}

fn items_by_name(catalog: &Catalog) -> HashMap<&str, i64> {
    let mut names: HashMap<&str, i64> = HashMap::new();
    for (id, item) in &catalog.items {
        if !item.rift {
            continue;
        }
        names
            .entry(item.name.as_str())
            .and_modify(|current| {
                if *id < *current {
                    *current = *id;
                }
            })
            .or_insert(*id);
    }
    names
}

fn ranked_row(
    line: &str,
    heading: &str,
    names: &HashMap<&str, i64>,
    catalog: &Catalog,
) -> Option<RankedItem> {
    let line = line.trim();
    if !line.starts_with('|') {
        return None;
    }
    let cells: Vec<&str> = line
        .trim_matches('|')
        .split('|')
        .map(str::trim)
        .collect();
    if cells.len() < 3 || cells[0] == heading || cells[0].starts_with('-') {
        return None;
    }
    let id = *names.get(cells[0])?;
    let games = cells[1].replace(',', "").parse::<i64>().ok()?;
    let win_rate = cells[2].trim_end_matches('%').parse::<f64>().ok()? / 100.0;
    if games <= 0 {
        return None;
    }
    Some(RankedItem {
        item: item_stack(catalog, id, 1),
        win_rate,
        games,
    })
}

pub async fn champion_key_for(patch: &str, champion_id: i64) -> Result<String, String> {
    if champion_id <= 0 {
        return Err("챔피언을 확인하지 못했습니다.".to_string());
    }
    let http = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .user_agent(opgg::CLIENT_APP)
        .build()
        .map_err(|_| "챔피언 정보를 찾지 못했습니다.".to_string())?;
    let catalog = catalog_for(&http, patch).await?;
    catalog
        .champions
        .get(&champion_id)
        .map(|info| info.key.clone())
        .ok_or_else(|| "챔피언 정보를 찾지 못했습니다.".to_string())
}

fn known_champion_key(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 20
        && value.chars().all(|ch| ch.is_ascii_alphanumeric())
}

fn champion_by_key<'a>(catalog: &'a Catalog, key: &str) -> Option<&'a ChampionInfo> {
    catalog
        .champions
        .values()
        .find(|info| info.key.eq_ignore_ascii_case(key))
}

struct ChampionInfo {
    face: ChampionFace,
    key: String,
}

struct ItemInfo {
    name: String,
    image_url: String,
    support: bool,
    rift: bool,
    gold: i64,
    stats: Vec<ItemStat>,
    effect: String,
}

struct Catalog {
    patch: String,
    version: String,
    champions: HashMap<i64, ChampionInfo>,
    spells: HashMap<i64, Icon>,
    items: HashMap<i64, ItemInfo>,
    runes: HashMap<i64, Icon>,
    styles: HashMap<i64, String>,
    trees: HashMap<i64, Vec<Vec<Icon>>>,
    rune_text: HashMap<i64, String>,
}

fn catalogs() -> &'static Mutex<HashMap<String, Catalog>> {
    static CATALOGS: OnceLock<Mutex<HashMap<String, Catalog>>> = OnceLock::new();
    CATALOGS.get_or_init(|| Mutex::new(HashMap::new()))
}

fn versions() -> &'static Mutex<Vec<String>> {
    static VERSIONS: OnceLock<Mutex<Vec<String>>> = OnceLock::new();
    VERSIONS.get_or_init(|| Mutex::new(Vec::new()))
}

async fn catalog_for(http: &reqwest::Client, patch: &str) -> Result<Catalog, String> {
    let short = if patch.is_empty() {
        short_patch(&latest_version(http).await?)
    } else {
        short_patch(patch)
    };
    if let Some(catalog) = catalogs().lock().expect("catalog").get(&short).cloned() {
        return Ok(catalog);
    }
    let version = version_for(http, &short).await?;
    let catalog = download_catalog(http, &short, &version).await?;
    catalogs()
        .lock()
        .expect("catalog")
        .insert(short, catalog.clone());
    Ok(catalog)
}

async fn latest_version(http: &reqwest::Client) -> Result<String, String> {
    let list = version_list(http).await?;
    list.into_iter()
        .next()
        .ok_or_else(|| "게임 데이터를 불러오지 못했습니다.".to_string())
}

async fn version_for(http: &reqwest::Client, patch: &str) -> Result<String, String> {
    let list = version_list(http).await?;
    list.into_iter()
        .find(|version| version == patch || version.starts_with(&format!("{patch}.")))
        .ok_or_else(|| "게임 데이터를 불러오지 못했습니다.".to_string())
}

async fn version_list(http: &reqwest::Client) -> Result<Vec<String>, String> {
    {
        let cached = versions().lock().expect("versions");
        if !cached.is_empty() {
            return Ok(cached.clone());
        }
    }
    let response = http
        .get(format!("{PAGE_NAME}/api/versions.json"))
        .send()
        .await
        .map_err(|_| "게임 데이터를 불러오지 못했습니다.".to_string())?;
    if !response.status().is_success() {
        return Err("게임 데이터를 불러오지 못했습니다.".to_string());
    }
    let list = response
        .json::<Vec<String>>()
        .await
        .map_err(|_| "게임 데이터를 불러오지 못했습니다.".to_string())?;
    *versions().lock().expect("versions") = list.clone();
    Ok(list)
}

async fn download_catalog(
    http: &reqwest::Client,
    patch: &str,
    version: &str,
) -> Result<Catalog, String> {
    let base = format!("{PAGE_NAME}/cdn/{version}/data/ko_KR");
    let champion_url = format!("{base}/champion.json");
    let summoner_url = format!("{base}/summoner.json");
    let item_url = format!("{base}/item.json");
    let rune_url = format!("{base}/runesReforged.json");
    let (champions, summoners, items, runes) = tokio::try_join!(
        get_json(http, &champion_url),
        get_json(http, &summoner_url),
        get_json(http, &item_url),
        get_json(http, &rune_url),
    )?;
    let (rune_icons, styles, trees, rune_text) = parse_runes(&runes, version);
    Ok(Catalog {
        patch: patch.to_string(),
        version: version.to_string(),
        champions: parse_champions(&champions, version),
        spells: parse_spells(&summoners, version),
        items: parse_items(&items, version),
        runes: rune_icons,
        styles,
        trees,
        rune_text,
    })
}

async fn get_json(http: &reqwest::Client, url: &str) -> Result<Value, String> {
    let response = http
        .get(url)
        .send()
        .await
        .map_err(|_| "게임 데이터를 불러오지 못했습니다.".to_string())?;
    if !response.status().is_success() {
        return Err("게임 데이터를 불러오지 못했습니다.".to_string());
    }
    response
        .json()
        .await
        .map_err(|_| "게임 데이터를 불러오지 못했습니다.".to_string())
}

fn parse_champions(value: &Value, version: &str) -> HashMap<i64, ChampionInfo> {
    let Some(data) = value.get("data").and_then(Value::as_object) else {
        return HashMap::new();
    };
    let mut champions = HashMap::new();
    for champ in data.values() {
        let Some(id) = number_string(champ.get("key")) else {
            continue;
        };
        let Some(key) = champ.get("id").and_then(Value::as_str) else {
            continue;
        };
        let Some(name) = champ.get("name").and_then(Value::as_str) else {
            continue;
        };
        if key.is_empty() || name.is_empty() {
            continue;
        }
        champions.insert(
            id,
            ChampionInfo {
                face: ChampionFace {
                    id,
                    name: name.to_string(),
                    image_url: portrait_url(&format!(
                        "https://opgg-static.akamaized.net/meta/images/lol/{version}/champion/{key}.png"
                    )),
                },
                key: key.to_string(),
            },
        );
    }
    champions
}

fn parse_spells(value: &Value, version: &str) -> HashMap<i64, Icon> {
    let Some(data) = value.get("data").and_then(Value::as_object) else {
        return HashMap::new();
    };
    let mut spells = HashMap::new();
    for spell in data.values() {
        let Some(id) = number_string(spell.get("key")) else {
            continue;
        };
        let Some(name) = spell.get("name").and_then(Value::as_str) else {
            continue;
        };
        let Some(file) = spell.pointer("/image/full").and_then(Value::as_str) else {
            continue;
        };
        spells.insert(
            id,
            Icon {
                id,
                name: name.to_string(),
                image_url: icon_url(version, "spell", file),
            },
        );
    }
    spells
}

fn parse_items(value: &Value, version: &str) -> HashMap<i64, ItemInfo> {
    let Some(data) = value.get("data").and_then(Value::as_object) else {
        return HashMap::new();
    };
    let mut items = HashMap::new();
    for (id, item) in data {
        let Ok(id) = id.parse::<i64>() else {
            continue;
        };
        let Some(name) = item.get("name").and_then(Value::as_str) else {
            continue;
        };
        let support = item
            .get("tags")
            .and_then(Value::as_array)
            .is_some_and(|tags| tags.iter().any(|tag| tag.as_str() == Some("GoldPer")));
        let rift = item
            .get("maps")
            .and_then(|maps| maps.get("11"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let description = item.get("description").and_then(Value::as_str).unwrap_or("");
        let gold = item
            .get("gold")
            .and_then(|gold| gold.get("total"))
            .and_then(Value::as_i64)
            .unwrap_or(0);
        items.insert(
            id,
            ItemInfo {
                name: name.to_string(),
                image_url: icon_url(version, "item", &format!("{id}.png")),
                support,
                rift,
                gold,
                stats: item_stats(description),
                effect: item_effect(description),
            },
        );
    }
    items
}

fn parse_runes(
    value: &Value,
    version: &str,
) -> (
    HashMap<i64, Icon>,
    HashMap<i64, String>,
    HashMap<i64, Vec<Vec<Icon>>>,
    HashMap<i64, String>,
) {
    let Some(styles) = value.as_array() else {
        return (HashMap::new(), HashMap::new(), HashMap::new(), HashMap::new());
    };
    let mut runes = HashMap::new();
    let mut names = HashMap::new();
    let mut trees = HashMap::new();
    let mut text = HashMap::new();
    for style in styles {
        let Some(id) = style.get("id").and_then(Value::as_i64) else {
            continue;
        };
        if let Some(name) = style.get("name").and_then(Value::as_str) {
            names.insert(id, name.to_string());
        }
        let Some(slots) = style.get("slots").and_then(Value::as_array) else {
            continue;
        };
        let mut rows = Vec::new();
        for slot in slots {
            let Some(list) = slot.get("runes").and_then(Value::as_array) else {
                continue;
            };
            let mut row = Vec::new();
            for rune in list {
                let Some(rune_id) = rune.get("id").and_then(Value::as_i64) else {
                    continue;
                };
                let Some(name) = rune.get("name").and_then(Value::as_str) else {
                    continue;
                };
                let icon = Icon {
                    id: rune_id,
                    name: name.to_string(),
                    image_url: icon_url(version, "perk", &format!("{rune_id}.png")),
                };
                if let Some(desc) = rune.get("longDesc").and_then(Value::as_str) {
                    let plain = plain_text(desc);
                    if !plain.is_empty() {
                        text.insert(rune_id, plain);
                    }
                }
                runes.insert(rune_id, icon.clone());
                row.push(icon);
            }
            if !row.is_empty() {
                rows.push(row);
            }
        }
        trees.insert(id, rows);
    }
    (runes, names, trees, text)
}

fn item_stats(description: &str) -> Vec<ItemStat> {
    let Some(block) = tagged(description, "stats") else {
        return Vec::new();
    };
    block
        .split("<br>")
        .filter_map(|line| {
            let value = tagged(line, "attention")?.trim().to_string();
            if value.is_empty() {
                return None;
            }
            let label = plain_text(&line.replace(&format!("<attention>{value}</attention>"), ""));
            if label.is_empty() {
                return None;
            }
            Some(ItemStat { label, value })
        })
        .collect()
}

fn item_effect(description: &str) -> String {
    let source = strip_block(description, "stats");
    render_effect(&source)
        .split('\n')
        .map(str::trim)
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}

fn strip_block(value: &str, name: &str) -> String {
    let open = format!("<{name}>");
    let close = format!("</{name}>");
    let Some(start) = value.find(&open) else {
        return value.to_string();
    };
    let Some(end) = value.find(&close) else {
        return value.to_string();
    };
    format!("{}{}", &value[..start], &value[end + close.len()..])
}

enum EffectTag {
    Break,
    Open(&'static str),
    Close(&'static str),
    Skip,
}

fn effect_tag(raw: &str) -> EffectTag {
    let closing = raw.starts_with('/');
    let name = raw
        .trim()
        .trim_start_matches('/')
        .trim_end_matches('/')
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if name == "br" || name == "li" {
        return if closing {
            EffectTag::Skip
        } else {
            EffectTag::Break
        };
    }
    let (open, close) = match name.as_str() {
        "passive" | "active" | "unique" | "spellname" | "spell" | "jadeunique" | "b" => {
            ("<strong>", "</strong>")
        }
        "keywordmajor" => ("<strong class=\"keyword\">", "</strong>"),
        "scalearmor" => ("<span class=\"armor\">", "</span>"),
        "scalemr" => ("<span class=\"mr\">", "</span>"),
        "scalead" | "physicaldamage" | "scalelethality" | "armorpen" | "lifesteal"
        | "omnivamp" | "scalecrit" | "danger" => ("<span class=\"physical\">", "</span>"),
        "scaleap" | "magicdamage" | "prismatic" => ("<span class=\"magic\">", "</span>"),
        "scalehealth" | "healing" | "health" => ("<span class=\"health\">", "</span>"),
        "scalemana" => ("<span class=\"mana\">", "</span>"),
        "attackspeed" | "speed" | "ms" => ("<span class=\"speed\">", "</span>"),
        "truedamage" => ("<span class=\"true\">", "</span>"),
        "shield" => ("<span class=\"shield\">", "</span>"),
        "keyword" | "keywordstealth" | "onhit" | "status" => ("<span class=\"keyword\">", "</span>"),
        "attention" | "ornnbonus" | "buffedstat" | "gold" | "raritylegendary" | "raritymythic"
        | "raritygeneric" => ("<span class=\"gold\">", "</span>"),
        "rules" | "flavortext" | "jaderules" | "jadelimit" => ("<span class=\"rules\">", "</span>"),
        _ => return EffectTag::Skip,
    };
    if closing {
        EffectTag::Close(close)
    } else {
        EffectTag::Open(open)
    }
}

fn render_effect(value: &str) -> String {
    let mut out = String::new();
    let mut rest = value;
    while let Some(start) = rest.find('<') {
        push_effect_text(&mut out, &rest[..start]);
        let Some(end) = rest[start..].find('>') else {
            push_effect_text(&mut out, &rest[start..]);
            rest = "";
            break;
        };
        let tag = &rest[start + 1..start + end];
        rest = &rest[start + end + 1..];
        match effect_tag(tag) {
            EffectTag::Break => out.push('\n'),
            EffectTag::Open(markup) => out.push_str(markup),
            EffectTag::Close(markup) => out.push_str(markup),
            EffectTag::Skip => {}
        }
    }
    push_effect_text(&mut out, rest);
    out
}

fn push_effect_text(out: &mut String, text: &str) {
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.is_empty() {
        return;
    }
    if text.chars().next().is_some_and(char::is_whitespace)
        && !out.is_empty()
        && !out.ends_with('\n')
    {
        out.push(' ');
    }
    for (index, word) in words.iter().enumerate() {
        if index > 0 {
            out.push(' ');
        }
        push_escaped(out, word);
    }
    if text.chars().last().is_some_and(char::is_whitespace) {
        out.push(' ');
    }
}

fn push_escaped(out: &mut String, text: &str) {
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(ch),
        }
    }
}

fn tagged<'a>(value: &'a str, name: &str) -> Option<&'a str> {
    let start = value.find(&format!("<{name}>"))? + name.len() + 2;
    let rest = &value[start..];
    let end = rest.find(&format!("</{name}>"))?;
    Some(&rest[..end])
}

fn plain_text(value: &str) -> String {
    let marked = value
        .replace("<br>", "\n")
        .replace("<br/>", "\n")
        .replace("<br />", "\n");
    let mut out = String::new();
    let mut tag = false;
    for ch in marked.chars() {
        match ch {
            '<' => tag = true,
            '>' => tag = false,
            _ if !tag => out.push(ch),
            _ => {}
        }
    }
    out.split('\n')
        .map(|line| line.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}

fn build_from_value(
    value: &Value,
    region: &str,
    tier: &str,
    patch: &str,
    position: &str,
    champion_id: i64,
    catalog: &Catalog,
) -> Result<ChampionBuild, String> {
    let data = value
        .get("data")
        .ok_or_else(|| "빌드 응답을 읽지 못했습니다.".to_string())?;
    let info = catalog
        .champions
        .get(&champion_id)
        .ok_or_else(|| "챔피언 정보를 찾지 못했습니다.".to_string())?;
    let spells = spell_pairs(data.get("summoner_spells"), catalog, 2);
    let skill = skill_plan(data.get("skill_masteries"));
    let starter = item_row(data.get("starter_items"), catalog, false);
    let boots = item_row(data.get("boots"), catalog, false);
    let support_item = support_item(data.get("last_items"), catalog);
    let core = core_plan(data.get("core_items"), catalog);
    let rune = rune_loadout(data, catalog);
    let matchups = matchups(data.get("counters"), catalog);
    if spells.is_empty() && rune.is_none() && skill.is_none() {
        return Err("빌드를 찾지 못했습니다.".to_string());
    }
    Ok(ChampionBuild {
        region: region.to_string(),
        tier: tier.to_string(),
        patch: patch.to_string(),
        position: position.to_string(),
        champion: info.face.clone(),
        other: None,
        spells,
        skill,
        starter,
        boots,
        support_item,
        core,
        rune,
        matchups,
    })
}

fn spell_pairs(value: Option<&Value>, catalog: &Catalog, limit: usize) -> Vec<SpellPair> {
    let mut rows = rated_rows(value);
    rows.sort_by(|left, right| right.pick_rate.total_cmp(&left.pick_rate));
    rows.into_iter()
        .filter(|row| row.ids.len() == 2)
        .take(limit)
        .map(|row| {
            let (spell1_id, spell2_id) = spell_slots(row.ids[0], row.ids[1]);
            SpellPair {
                spells: row.ids.iter().map(|id| spell_icon(catalog, *id)).collect(),
                spell1_id,
                spell2_id,
                win_rate: ratio(row.win, row.play as f64),
                pick_rate: row.pick_rate,
                games: row.play,
            }
        })
        .collect()
}

fn spell_slots(first: i64, second: i64) -> (i64, i64) {
    const FLASH: i64 = 4;
    if first == FLASH {
        (second, first)
    } else if second == FLASH {
        (first, second)
    } else {
        (first, second)
    }
}

fn skill_plan(value: Option<&Value>) -> Option<SkillPlan> {
    let mut rows = value?.as_array()?.clone();
    rows.sort_by(|left, right| {
        number(right, "pick_rate").total_cmp(&number(left, "pick_rate"))
    });
    let mastery = rows.first()?;
    let mut builds = mastery
        .get("builds")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    builds.sort_by(|left, right| {
        number(right, "pick_rate").total_cmp(&number(left, "pick_rate"))
    });
    let priority = std::iter::once("R".to_string())
        .chain(letters(mastery.get("ids")))
        .collect::<Vec<_>>();
    let (order, win, play, pick_rate) = if let Some(build) = builds.first() {
        (
            letters(build.get("order")),
            number(build, "win"),
            number(build, "play"),
            number(build, "pick_rate"),
        )
    } else {
        (
            letters(mastery.get("ids")),
            number(mastery, "win"),
            number(mastery, "play"),
            number(mastery, "pick_rate"),
        )
    };
    if priority.len() < 2 || order.is_empty() {
        return None;
    }
    Some(SkillPlan {
        priority,
        order,
        win_rate: ratio(win, play),
        pick_rate,
        games: play as i64,
        skills: Vec::new(),
    })
}

fn skill_cache() -> &'static Mutex<HashMap<String, Vec<SkillTip>>> {
    static SKILLS: OnceLock<Mutex<HashMap<String, Vec<SkillTip>>>> = OnceLock::new();
    SKILLS.get_or_init(|| Mutex::new(HashMap::new()))
}

async fn champion_skills(http: &reqwest::Client, catalog: &Catalog, champion_id: i64) -> Vec<SkillTip> {
    let Some(info) = catalog.champions.get(&champion_id) else {
        return Vec::new();
    };
    let champion_key = info.key.clone();
    let cache_key = format!("{}|{champion_key}", catalog.version);
    if let Some(skills) = skill_cache().lock().expect("skills").get(&cache_key) {
        return skills.clone();
    }
    let url = format!(
        "{PAGE_NAME}/cdn/{}/data/ko_KR/champion/{champion_key}.json",
        catalog.version
    );
    let Ok(value) = get_json(http, &url).await else {
        return Vec::new();
    };
    let bin = fetch_spell_bin(http, &catalog.patch, &champion_key).await;
    let skills = parse_champion_skills(&value, &champion_key, &catalog.version, bin.as_ref());
    if !skills.is_empty() {
        skill_cache().lock().expect("skills").insert(cache_key, skills.clone());
    }
    skills
}

async fn fetch_spell_bin(http: &reqwest::Client, patch: &str, champion_key: &str) -> Option<Value> {
    let name = champion_key.to_ascii_lowercase();
    let patched = format!(
        "https://raw.communitydragon.org/{patch}/game/data/characters/{name}/{name}.bin.json"
    );
    if let Ok(value) = get_json(http, &patched).await {
        return Some(value);
    }
    let latest = format!(
        "https://raw.communitydragon.org/latest/game/data/characters/{name}/{name}.bin.json"
    );
    get_json(http, &latest).await.ok()
}

struct SpellFormulas {
    series: HashMap<String, Vec<f64>>,
    text: HashMap<String, String>,
}

fn skill_tooltip(value: &str, formulas: &SpellFormulas) -> String {
    let chars: Vec<char> = value.chars().collect();
    let mut text = String::new();
    let mut index = 0;
    while index < chars.len() {
        if chars[index] == '{' && chars.get(index + 1) == Some(&'{') {
            if let Some(end) = chars[index + 2..].windows(2).position(|pair| pair == ['}', '}']) {
                let inner: String = chars[index + 2..index + 2 + end].iter().collect();
                text.push_str(&lookup_placeholder(&inner, formulas));
                index += end + 4;
                continue;
            }
        }
        if chars[index] == '%' && chars.get(index + 1) == Some(&'i') && chars.get(index + 2) == Some(&':') {
            if let Some(end) = chars[index + 3..].iter().position(|ch| *ch == '%') {
                index += end + 4;
                continue;
            }
        }
        text.push(chars[index]);
        index += 1;
    }
    while text.contains("()") {
        text = text.replace("()", "");
    }
    render_effect(&text)
        .split('\n')
        .map(str::trim)
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}

fn lookup_placeholder(inner: &str, formulas: &SpellFormulas) -> String {
    let compact: String = inner.chars().filter(|ch| !ch.is_whitespace()).collect();
    if compact.eq_ignore_ascii_case("spellmodifierdescriptionappend") || is_live_slot(&compact) {
        return String::new();
    }
    let (name, scale) = split_scale(&compact);
    let key = name.to_ascii_lowercase();
    if (scale - 1.0).abs() < 0.0001 {
        if let Some(text) = formulas.text.get(&key) {
            return text.clone();
        }
    }
    if let Some(values) = formulas.series.get(&key) {
        let scaled: Vec<f64> = values.iter().map(|value| value * scale).collect();
        return wrap_many(&format_numbers(&scaled));
    }
    formulas.text.get(&key).cloned().unwrap_or_default()
}

fn is_live_slot(name: &str) -> bool {
    let mut chars = name.chars();
    matches!(chars.next(), Some('f' | 'F' | 'a' | 'A'))
        && chars.next().is_some_and(|ch| ch.is_ascii_digit())
        && chars.all(|ch| ch.is_ascii_digit())
}

fn split_scale(expr: &str) -> (String, f64) {
    for (op, divide) in [('*', false), ('/', true)] {
        let Some((name, rest)) = expr.split_once(op) else {
            continue;
        };
        if name.is_empty() {
            continue;
        }
        if let Ok(number) = rest.parse::<f64>() {
            if divide && number == 0.0 {
                return (expr.to_string(), 1.0);
            }
            let scale = if divide { 1.0 / number } else { number };
            return (name.to_string(), scale);
        }
    }
    (expr.to_string(), 1.0)
}

fn spell_formulas(bin: Option<&Value>, script: &str, maxrank: usize) -> SpellFormulas {
    let mut formulas = SpellFormulas {
        series: HashMap::new(),
        text: HashMap::new(),
    };
    let Some(spell) = bin
        .and_then(|value| find_script(value, script))
        .and_then(|entry| entry.get("mSpell"))
    else {
        return formulas;
    };
    if let Some(rows) = spell.get("DataValues").and_then(Value::as_array) {
        for row in rows {
            let Some(name) = row.get("name").and_then(Value::as_str) else {
                continue;
            };
            let values = number_list(row.get("values"));
            let ranks = rank_slice(&values, maxrank);
            if !ranks.is_empty() {
                formulas.series.insert(name.to_ascii_lowercase(), ranks);
            }
        }
    }
    if let Some(calcs) = spell.get("mSpellCalculations").and_then(Value::as_object) {
        for (name, calc) in calcs {
            if let Some(text) = format_calculation(calc, &formulas.series) {
                formulas.text.insert(name.to_ascii_lowercase(), text);
            }
        }
    }
    formulas
}

fn find_script<'a>(bin: &'a Value, script: &str) -> Option<&'a Value> {
    bin.as_object()?.values().find(|entry| {
        entry
            .get("mScriptName")
            .and_then(Value::as_str)
            .is_some_and(|name| name.eq_ignore_ascii_case(script))
    })
}

fn number_list(value: Option<&Value>) -> Vec<f64> {
    value
        .and_then(Value::as_array)
        .map(|list| list.iter().filter_map(Value::as_f64).collect())
        .unwrap_or_default()
}

fn rank_slice(values: &[f64], maxrank: usize) -> Vec<f64> {
    if values.is_empty() || maxrank == 0 {
        return Vec::new();
    }
    let start = if values.len() > maxrank { 1 } else { 0 };
    values.iter().skip(start).take(maxrank).copied().collect()
}

fn format_calculation(calc: &Value, series: &HashMap<String, Vec<f64>>) -> Option<String> {
    let parts = calc.get("mFormulaParts")?.as_array()?;
    let pieces: Vec<String> = parts
        .iter()
        .filter_map(|part| format_part(part, series))
        .filter(|piece| !piece.is_empty())
        .collect();
    join_pieces(pieces)
}

fn join_pieces(pieces: Vec<String>) -> Option<String> {
    if pieces.is_empty() {
        return None;
    }
    if pieces.len() == 1 {
        return Some(wrap_many(&pieces[0]));
    }
    Some(format!("({})", pieces.join(" + ")))
}

fn format_part(part: &Value, series: &HashMap<String, Vec<f64>>) -> Option<String> {
    let kind = part.get("__type").and_then(Value::as_str).unwrap_or("");
    match kind {
        "NamedDataValueCalculationPart" => {
            let name = part.get("mDataValue")?.as_str()?.to_ascii_lowercase();
            Some(format_numbers(series.get(&name)?))
        }
        "StatByCoefficientCalculationPart" => {
            let coeff = part.get("mCoefficient")?.as_f64()?;
            Some(format_ratio(part.get("mStat").and_then(Value::as_i64), &[coeff]))
        }
        "StatByNamedDataValueCalculationPart" => {
            let name = part.get("mDataValue")?.as_str()?.to_ascii_lowercase();
            Some(format_ratio(part.get("mStat").and_then(Value::as_i64), series.get(&name)?))
        }
        "ProductOfSubPartsCalculationPart" => {
            let left = number_series(part.get("mPart1")?, series)?;
            let right = number_series(part.get("mPart2")?, series)?;
            let len = left.len().max(right.len());
            let product: Vec<f64> = (0..len).map(|index| series_at(&left, index) * series_at(&right, index)).collect();
            Some(format_numbers(&product))
        }
        "NumberCalculationPart" => Some(format_num(part.get("mNumber")?.as_f64()?)),
        _ => None,
    }
}

fn number_series(part: &Value, series: &HashMap<String, Vec<f64>>) -> Option<Vec<f64>> {
    match part.get("__type").and_then(Value::as_str)? {
        "NamedDataValueCalculationPart" => {
            let name = part.get("mDataValue")?.as_str()?.to_ascii_lowercase();
            series.get(&name).cloned()
        }
        "NumberCalculationPart" => Some(vec![part.get("mNumber")?.as_f64()?]),
        _ => None,
    }
}

fn series_at(values: &[f64], index: usize) -> f64 {
    if values.len() == 1 {
        return values[0];
    }
    values.get(index).copied().unwrap_or(0.0)
}

fn format_ratio(stat: Option<i64>, ratios: &[f64]) -> String {
    let percents: Vec<f64> = ratios.iter().copied().map(|value| value * 100.0).collect();
    format!("{} {}%", stat_label(stat), wrap_many(&format_numbers(&percents)))
}

fn stat_label(stat: Option<i64>) -> &'static str {
    match stat {
        None | Some(0) => "주문력",
        Some(1) => "방어력",
        Some(2) => "공격력",
        Some(3) => "공격 속도",
        Some(4) => "치명타 확률",
        Some(5) => "치명타 피해",
        Some(6) | Some(12) => "체력",
        Some(7) => "체력 재생",
        Some(8) => "마법 저항력",
        Some(9) => "마나",
        Some(10) => "마나 재생",
        Some(11) => "이동 속도",
        _ => "능력치",
    }
}

fn format_numbers(values: &[f64]) -> String {
    let nums: Vec<String> = values.iter().copied().map(format_num).collect();
    if nums.is_empty() {
        return String::new();
    }
    if nums.iter().skip(1).all(|item| item == &nums[0]) {
        return nums[0].clone();
    }
    nums.join("/")
}

fn wrap_many(text: &str) -> String {
    if text.contains('/') {
        format!("({text})")
    } else {
        text.to_string()
    }
}

fn format_num(value: f64) -> String {
    let rounded = (value * 1000.0).round() / 1000.0;
    if (rounded - rounded.round()).abs() < 0.0005 {
        return format!("{}", rounded.round() as i64);
    }
    format!("{rounded:.3}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_string()
}

fn shown_list(value: Option<&Value>) -> String {
    let text = value.and_then(Value::as_str).unwrap_or("").trim();
    let blank = text.is_empty()
        || text.split('/').all(|part| part.trim().parse::<f64>().is_ok_and(|number| number == 0.0));
    if blank { String::new() } else { text.to_string() }
}

fn parse_champion_skills(value: &Value, key: &str, version: &str, bin: Option<&Value>) -> Vec<SkillTip> {
    let letters = ["Q", "W", "E", "R"];
    let Some(spells) = value
        .pointer(&format!("/data/{key}/spells"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };
    spells
        .iter()
        .take(letters.len())
        .enumerate()
        .filter_map(|(index, spell)| {
            let name = spell.get("name").and_then(Value::as_str)?;
            let file = spell.pointer("/image/full").and_then(Value::as_str)?;
            if name.is_empty() || file.is_empty() {
                return None;
            }
            let raw = spell
                .get("tooltip")
                .and_then(Value::as_str)
                .filter(|text| !text.is_empty())
                .or_else(|| spell.get("description").and_then(Value::as_str))
                .unwrap_or("");
            let maxrank = spell.get("maxrank").and_then(Value::as_i64).unwrap_or(5).max(1) as usize;
            let script = spell.get("id").and_then(Value::as_str).unwrap_or("");
            let formulas = spell_formulas(bin, script, maxrank);
            Some(SkillTip {
                letter: letters[index].to_string(),
                name: name.to_string(),
                image_url: icon_url(version, "spell", file),
                description: skill_tooltip(raw, &formulas),
                cost: shown_list(spell.get("costBurn")),
                cooldown: shown_list(spell.get("cooldownBurn")),
            })
        })
        .collect()
}

fn item_row(value: Option<&Value>, catalog: &Catalog, support_only: bool) -> Vec<ItemStack> {
    let rows = rated_rows(value);
    let Some(row) = rows.into_iter().max_by(|left, right| left.pick_rate.total_cmp(&right.pick_rate)) else {
        return Vec::new();
    };
    stacks(&row.ids, catalog, support_only)
}

fn support_item(value: Option<&Value>, catalog: &Catalog) -> Option<ItemStack> {
    let mut rows = rated_rows(value);
    rows.sort_by(|left, right| right.pick_rate.total_cmp(&left.pick_rate));
    for row in rows {
        for id in row.ids {
            if catalog.items.get(&id).is_some_and(|item| item.support) {
                return Some(item_stack(catalog, id, 1));
            }
        }
    }
    None
}

fn core_plan(value: Option<&Value>, catalog: &Catalog) -> Option<ItemPlan> {
    let mut rows = rated_rows(value);
    let row = rows.iter_mut().max_by(|left, right| left.pick_rate.total_cmp(&right.pick_rate))?;
    let items = stacks(&row.ids, catalog, false);
    if items.is_empty() {
        return None;
    }
    Some(ItemPlan {
        items,
        win_rate: ratio(row.win, row.play as f64),
        pick_rate: row.pick_rate,
        games: row.play,
    })
}

fn rune_loadout(data: &Value, catalog: &Catalog) -> Option<RuneLoadout> {
    let mut pages = data
        .get("rune_pages")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    pages.sort_by(|left, right| number(right, "pick_rate").total_cmp(&number(left, "pick_rate")));
    let page = pages.first()?;
    let mut builds = page
        .get("builds")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    builds.sort_by(|left, right| number(right, "pick_rate").total_cmp(&number(left, "pick_rate")));
    let build = builds.first().unwrap_or(page);
    let primary_style_id = build.get("primary_page_id").and_then(Value::as_i64)?;
    let sub_style_id = build.get("secondary_page_id").and_then(Value::as_i64)?;
    let primary = ids_of(build.get("primary_rune_ids"));
    let secondary = ids_of(build.get("secondary_rune_ids"));
    let stats = ids_of(build.get("stat_mod_ids"));
    if primary.is_empty() {
        return None;
    }
    let mut perk_ids = primary.clone();
    perk_ids.extend(&secondary);
    perk_ids.extend(&stats);
    let play = number(build, "play");
    Some(RuneLoadout {
        primary_style_id,
        sub_style_id,
        primary_name: style_name(catalog, primary_style_id),
        sub_name: style_name(catalog, sub_style_id),
        perks: primary
            .iter()
            .chain(&secondary)
            .map(|id| rune_icon(catalog, *id))
            .collect(),
        shards: stats.iter().map(|id| shard_icon(&catalog.version, *id)).collect(),
        perk_ids,
        win_rate: ratio(number(build, "win"), play),
        pick_rate: number(build, "pick_rate"),
        games: play as i64,
    })
}

fn detail_from_value(
    value: &Value,
    region: &str,
    tier: &str,
    patch: &str,
    position: &str,
    champion_id: i64,
    catalog: &Catalog,
) -> Result<ChampionDetail, String> {
    let data = value
        .get("data")
        .ok_or_else(|| "빌드 응답을 읽지 못했습니다.".to_string())?;
    let info = catalog
        .champions
        .get(&champion_id)
        .ok_or_else(|| "챔피언 정보를 찾지 못했습니다.".to_string())?;
    let spells = spell_pairs(data.get("summoner_spells"), catalog, 4);
    let skill = skill_plan(data.get("skill_masteries"));
    let runes = rune_pages(data, catalog);
    let starters = item_plans(data.get("starter_items"), catalog, None, 2);
    let boots = item_plans(data.get("boots"), catalog, None, 5);
    let cores = item_plans(data.get("core_items"), catalog, None, 6);
    let counters = matchups(data.get("counters"), catalog);
    if spells.is_empty() && runes.is_empty() && skill.is_none() {
        return Err("빌드를 찾지 못했습니다.".to_string());
    }
    Ok(ChampionDetail {
        region: region.to_string(),
        tier: tier.to_string(),
        patch: patch.to_string(),
        position: position.to_string(),
        champion: info.face.clone(),
        spells,
        skill,
        runes,
        starters,
        boots,
        cores,
        fourth_items: Vec::new(),
        fifth_items: Vec::new(),
        matchups: counters,
    })
}

fn rune_pages(data: &Value, catalog: &Catalog) -> Vec<RunePage> {
    let mut pages = data
        .get("rune_pages")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    pages.sort_by(|left, right| number(right, "pick_rate").total_cmp(&number(left, "pick_rate")));
    pages
        .into_iter()
        .take(4)
        .filter_map(|page| {
            let primary_style_id = page.get("primary_page_id").and_then(Value::as_i64)?;
            let sub_style_id = page.get("secondary_page_id").and_then(Value::as_i64)?;
            let play = number(&page, "play");
            if play <= 0.0 {
                return None;
            }
            let mut builds = page
                .get("builds")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default();
            builds.sort_by(|left, right| {
                number(right, "pick_rate").total_cmp(&number(left, "pick_rate"))
            });
            let build = builds.first();
            let primary = build
                .map(|row| ids_of(row.get("primary_rune_ids")))
                .unwrap_or_default();
            let secondary = build
                .map(|row| ids_of(row.get("secondary_rune_ids")))
                .unwrap_or_default();
            let stats = build
                .map(|row| ids_of(row.get("stat_mod_ids")))
                .unwrap_or_default();
            let mut perk_ids = primary.clone();
            perk_ids.extend(&secondary);
            perk_ids.extend(&stats);
            Some(RunePage {
                primary_style_id,
                sub_style_id,
                primary_name: style_name(catalog, primary_style_id),
                sub_name: style_name(catalog, sub_style_id),
                primary_icon: icon_url(&catalog.version, "perkStyle", &format!("{primary_style_id}.png")),
                sub_icon: icon_url(&catalog.version, "perkStyle", &format!("{sub_style_id}.png")),
                win_rate: ratio(number(&page, "win"), play),
                pick_rate: number(&page, "pick_rate"),
                games: play as i64,
                perk_ids,
                primary_rows: style_rows(catalog, primary_style_id, &primary, false),
                secondary_rows: style_rows(catalog, sub_style_id, &secondary, true),
                shard_rows: shard_rows(&catalog.version, &stats),
            })
        })
        .collect()
}

fn style_rows(
    catalog: &Catalog,
    style_id: i64,
    selected: &[i64],
    skip_keystone: bool,
) -> Vec<Vec<RunePick>> {
    let Some(rows) = catalog.trees.get(&style_id) else {
        return vec![selected.iter().copied().map(|id| rune_pick(catalog, id, true)).collect()];
    };
    rows.iter()
        .skip(usize::from(skip_keystone))
        .map(|row| {
            row.iter()
                .map(|icon| RunePick {
                    id: icon.id,
                    name: icon.name.clone(),
                    image_url: icon.image_url.clone(),
                    selected: selected.contains(&icon.id),
                    description: catalog.rune_text.get(&icon.id).cloned().unwrap_or_default(),
                })
                .collect()
        })
        .collect()
}

fn rune_pick(catalog: &Catalog, id: i64, selected: bool) -> RunePick {
    let icon = rune_icon(catalog, id);
    RunePick {
        id: icon.id,
        name: icon.name,
        image_url: icon.image_url,
        selected,
        description: catalog.rune_text.get(&id).cloned().unwrap_or_default(),
    }
}

fn shard_rows(version: &str, selected: &[i64]) -> Vec<Vec<RunePick>> {
    const ROWS: [[i64; 3]; 3] = [[5008, 5005, 5007], [5008, 5010, 5001], [5011, 5013, 5001]];
    ROWS.iter()
        .enumerate()
        .map(|(index, row)| {
            let chosen = selected.get(index).copied();
            row.iter()
                .map(|id| RunePick {
                    id: *id,
                    name: shard_name(*id).to_string(),
                    image_url: shard_icon(version, *id).image_url,
                    selected: chosen == Some(*id),
                    description: shard_text(*id).to_string(),
                })
                .collect()
        })
        .collect()
}

fn item_plans(
    value: Option<&Value>,
    catalog: &Catalog,
    size: Option<usize>,
    limit: usize,
) -> Vec<ItemPlan> {
    let mut rows = rated_rows(value);
    rows.sort_by(|left, right| right.pick_rate.total_cmp(&left.pick_rate));
    rows.into_iter()
        .filter(|row| !row.ids.is_empty())
        .filter(|row| size.is_none_or(|size| row.ids.len() == size))
        .take(limit)
        .filter_map(|row| {
            let items = stacks(&row.ids, catalog, false);
            if items.is_empty() {
                return None;
            }
            Some(ItemPlan {
                items,
                win_rate: ratio(row.win, row.play as f64),
                pick_rate: row.pick_rate,
                games: row.play,
            })
        })
        .collect()
}

fn matchups(value: Option<&Value>, catalog: &Catalog) -> Vec<Matchup> {
    let Some(list) = value.and_then(Value::as_array) else {
        return Vec::new();
    };
    list.iter()
        .filter_map(|row| {
            let id = row.get("champion_id").and_then(Value::as_i64)?;
            let info = catalog.champions.get(&id)?;
            let play = number(row, "play");
            if play <= 0.0 {
                return None;
            }
            Some(Matchup {
                id,
                name: info.face.name.clone(),
                image_url: info.face.image_url.clone(),
                win_rate: ratio(number(row, "win"), play),
                games: play as i64,
            })
        })
        .collect()
}

struct Rated {
    ids: Vec<i64>,
    win: f64,
    play: i64,
    pick_rate: f64,
}

fn rated_rows(value: Option<&Value>) -> Vec<Rated> {
    let Some(list) = value.and_then(Value::as_array) else {
        return Vec::new();
    };
    list.iter()
        .filter_map(|row| {
            let play = number(row, "play") as i64;
            if play <= 0 {
                return None;
            }
            Some(Rated {
                ids: ids_of(row.get("ids")),
                win: number(row, "win"),
                play,
                pick_rate: number(row, "pick_rate"),
            })
        })
        .collect()
}

fn stacks(ids: &[i64], catalog: &Catalog, support_only: bool) -> Vec<ItemStack> {
    let mut out: Vec<ItemStack> = Vec::new();
    for id in ids {
        if support_only && !catalog.items.get(id).is_some_and(|item| item.support) {
            continue;
        }
        if let Some(last) = out.last_mut() {
            if last.id == *id {
                last.count += 1;
                continue;
            }
        }
        out.push(item_stack(catalog, *id, 1));
    }
    out
}

fn item_stack(catalog: &Catalog, id: i64, count: i64) -> ItemStack {
    let item = catalog.items.get(&id);
    ItemStack {
        id,
        name: item
            .map(|item| item.name.clone())
            .unwrap_or_else(|| format!("#{id}")),
        image_url: item
            .map(|item| item.image_url.clone())
            .unwrap_or_else(|| icon_url(&catalog.version, "item", &format!("{id}.png"))),
        count,
        gold: item.map(|item| item.gold).unwrap_or(0),
        stats: item.map(|item| item.stats.clone()).unwrap_or_default(),
        effect: item.map(|item| item.effect.clone()).unwrap_or_default(),
    }
}

fn spell_icon(catalog: &Catalog, id: i64) -> Icon {
    catalog.spells.get(&id).cloned().unwrap_or(Icon {
        id,
        name: format!("#{id}"),
        image_url: String::new(),
    })
}

fn rune_icon(catalog: &Catalog, id: i64) -> Icon {
    catalog.runes.get(&id).cloned().unwrap_or(Icon {
        id,
        name: format!("#{id}"),
        image_url: icon_url(&catalog.version, "perk", &format!("{id}.png")),
    })
}

fn shard_icon(version: &str, id: i64) -> Icon {
    Icon {
        id,
        name: shard_name(id).to_string(),
        image_url: icon_url(version, "perkShard", &format!("{id}.png")),
    }
}

fn style_name(catalog: &Catalog, id: i64) -> String {
    catalog
        .styles
        .get(&id)
        .cloned()
        .unwrap_or_else(|| format!("#{id}"))
}

fn shard_name(id: i64) -> &'static str {
    match id {
        5001 => "체력 증가",
        5002 => "방어력",
        5003 => "마법 저항력",
        5005 => "공격 속도",
        5007 => "스킬 가속",
        5008 => "적응형 능력치",
        5010 => "이동 속도",
        5011 => "체력",
        5013 => "강인함 및 둔화 저항",
        _ => "",
    }
}

fn shard_text(id: i64) -> &'static str {
    match id {
        5001 => "체력 +10~180 (레벨에 비례)",
        5005 => "공격 속도 +10%",
        5007 => "스킬 가속 +8",
        5008 => "적응형 능력치 +9",
        5010 => "이동 속도 +2.5%",
        5011 => "체력 +65",
        5013 => "강인함 및 둔화 저항 +15%",
        _ => "",
    }
}

fn ids_of(value: Option<&Value>) -> Vec<i64> {
    value
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(Value::as_i64)
                .filter(|id| *id > 0)
                .collect()
        })
        .unwrap_or_default()
}

fn letters(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(Value::as_str)
                .filter(|letter| matches!(*letter, "Q" | "W" | "E" | "R"))
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn number(value: &Value, key: &str) -> f64 {
    value.get(key).and_then(Value::as_f64).unwrap_or(0.0)
}

fn number_string(value: Option<&Value>) -> Option<i64> {
    value?.as_str()?.parse().ok()
}

fn ratio(win: f64, play: f64) -> f64 {
    if play <= 0.0 { 0.0 } else { win / play }
}

fn short_patch(version: &str) -> String {
    let mut parts = version.split('.');
    match (parts.next(), parts.next()) {
        (Some(major), Some(minor)) if !major.is_empty() && !minor.is_empty() => {
            format!("{major}.{minor}")
        }
        _ => version.to_string(),
    }
}

fn icon_url(version: &str, kind: &str, file: &str) -> String {
    format!(
        "https://opgg-static.akamaized.net/meta/images/lol/{version}/{kind}/{file}?image=q_auto:good,f_png,w_64"
    )
}

impl Clone for Catalog {
    fn clone(&self) -> Self {
        Self {
            patch: self.patch.clone(),
            version: self.version.clone(),
            champions: self.champions.clone(),
            spells: self.spells.clone(),
            items: self.items.clone(),
            runes: self.runes.clone(),
            styles: self.styles.clone(),
            trees: self.trees.clone(),
            rune_text: self.rune_text.clone(),
        }
    }
}

impl Clone for ChampionInfo {
    fn clone(&self) -> Self {
        Self {
            face: self.face.clone(),
            key: self.key.clone(),
        }
    }
}

impl Clone for ItemInfo {
    fn clone(&self) -> Self {
        Self {
            name: self.name.clone(),
            image_url: self.image_url.clone(),
            support: self.support,
            rift: self.rift,
            gold: self.gold,
            stats: self.stats.clone(),
            effect: self.effect.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn catalog() -> Catalog {
        let mut champions = HashMap::new();
        for (id, key, name) in [
            (497, "Rakan", "라칸"),
            (235, "Senna", "세나"),
            (21, "MissFortune", "미스 포츈"),
            (1, "Annie", "애니"),
        ] {
            champions.insert(
                id,
                ChampionInfo {
                    face: ChampionFace {
                        id,
                        name: name.to_string(),
                        image_url: format!("https://example.test/{key}.png"),
                    },
                    key: key.to_string(),
                },
            );
        }
        let spell = |id: i64, name: &str| Icon {
            id,
            name: name.to_string(),
            image_url: format!("https://example.test/spell/{id}.png"),
        };
        let item = |id: i64, name: &str, support: bool| {
            (
                id,
                ItemInfo {
                    name: name.to_string(),
                    image_url: format!("https://example.test/item/{id}.png"),
                    support,
                    rift: true,
                    gold: 0,
                    stats: Vec::new(),
                    effect: String::new(),
                },
            )
        };
        Catalog {
            patch: "16.23".to_string(),
            version: "16.23.1".to_string(),
            champions,
            spells: HashMap::from([
                (4, spell(4, "점멸")),
                (7, spell(7, "회복")),
                (3, spell(3, "탈진")),
            ]),
            items: HashMap::from([
                item(2003, "체력 물약", false),
                item(3158, "명석함의 아이오니아 장화", false),
                item(3869, "천상의 이의", true),
                item(3050, "지크의 융합", false),
                item(3190, "강철의 솔라리 펜던트", false),
            ]),
            runes: HashMap::from([(8465, spell(8465, "수호자"))]),
            styles: HashMap::from([(8400, "결의".to_string()), (8100, "지배".to_string())]),
            trees: HashMap::new(),
            rune_text: HashMap::new(),
        }
    }

    #[test]
    fn reads_the_highest_pick_build() {
        let text = r#"{
            "data": {
                "summoner_spells": [
                    {"ids":[4,14],"win":1,"play":5,"pick_rate":0.05},
                    {"ids":[4,7],"win":52,"play":100,"pick_rate":0.80},
                    {"ids":[3,4],"win":10,"play":20,"pick_rate":0.10}
                ],
                "starter_items": [{"ids":[2003,2003],"win":50,"play":100,"pick_rate":0.97}],
                "boots": [{"ids":[3158],"win":40,"play":80,"pick_rate":0.70}],
                "last_items": [
                    {"ids":[3050],"win":10,"play":90,"pick_rate":0.90},
                    {"ids":[3869],"win":30,"play":60,"pick_rate":0.65}
                ],
                "core_items": [{"ids":[3050,3190],"win":35,"play":56,"pick_rate":0.20}],
                "skill_masteries": [{
                    "ids":["W","E","Q"],
                    "play":90,"win":60,"pick_rate":0.89,
                    "builds":[{"order":["W","E","Q","W","W","R"],"play":40,"win":28,"pick_rate":0.34}]
                }],
                "rune_pages": [{
                    "primary_page_id":8400,"secondary_page_id":8100,"play":80,"win":42,"pick_rate":0.61,
                    "builds":[{
                        "primary_page_id":8400,
                        "primary_rune_ids":[8465,8463,8473,8242],
                        "secondary_page_id":8100,
                        "secondary_rune_ids":[8106,8137],
                        "stat_mod_ids":[5008,5008,5001],
                        "play":50,"win":26,"pick_rate":0.64
                    }]
                }],
                "counters": [
                    {"champion_id":235,"play":200,"win":80},
                    {"champion_id":21,"play":150,"win":120},
                    {"champion_id":1,"play":10,"win":1}
                ]
            },
            "meta": {"version":"16.23"}
        }"#;
        let value: Value = serde_json::from_str(text).unwrap();
        let catalog = catalog();
        let build = build_from_value(&value, "kr", "gold_plus", "16.23", "support", 497, &catalog)
            .unwrap();
        assert_eq!(build.champion.name, "라칸");
        assert_eq!(build.spells.len(), 2);
        assert_eq!(build.spells[0].spells[0].name, "점멸");
        assert_eq!(build.spells[0].spell1_id, 7);
        assert_eq!(build.spells[0].spell2_id, 4);
        assert!((build.spells[0].pick_rate - 0.80).abs() < 0.001);
        assert!((build.spells[0].win_rate - 0.52).abs() < 0.001);
        assert_eq!(build.starter[0].count, 2);
        assert_eq!(build.boots[0].name, "명석함의 아이오니아 장화");
        assert_eq!(build.support_item.unwrap().name, "천상의 이의");
        let core = build.core.unwrap();
        assert_eq!(core.items.len(), 2);
        assert!((core.win_rate - 35.0 / 56.0).abs() < 0.001);
        let skill = build.skill.unwrap();
        assert_eq!(skill.priority, vec!["R", "W", "E", "Q"]);
        assert_eq!(skill.order[0], "W");
        assert!((skill.pick_rate - 0.34).abs() < 0.001);
        let rune = build.rune.unwrap();
        assert_eq!(rune.primary_name, "결의");
        assert_eq!(rune.sub_name, "지배");
        assert_eq!(rune.perk_ids.len(), 9);
        assert_eq!(rune.perks[0].name, "수호자");
        assert!((rune.pick_rate - 0.64).abs() < 0.001);
        assert!((rune.win_rate - 0.52).abs() < 0.001);
        assert_eq!(build.matchups.len(), 3);
        assert!((build.matchups[0].win_rate - 0.4).abs() < 0.001);
    }

    #[test]
    fn keeps_the_detail_rows_the_screen_shows() {
        let mut catalog = catalog();
        catalog.styles.insert(8200, "마법".to_string());
        catalog.styles.insert(8300, "영감".to_string());
        catalog.styles.insert(8000, "정밀".to_string());
        catalog.trees.insert(
            8400,
            vec![
                vec![Icon {
                    id: 8439,
                    name: "여진".to_string(),
                    image_url: "https://example.test/8439.png".to_string(),
                }],
                vec![Icon {
                    id: 8444,
                    name: "재생의 바람".to_string(),
                    image_url: "https://example.test/8444.png".to_string(),
                }],
            ],
        );
        catalog.trees.insert(
            8200,
            vec![vec![
                Icon {
                    id: 8229,
                    name: "난입".to_string(),
                    image_url: "https://example.test/8229.png".to_string(),
                },
                Icon {
                    id: 8230,
                    name: "콩".to_string(),
                    image_url: "https://example.test/8230.png".to_string(),
                },
            ]],
        );
        let text = r#"{
            "data": {
                "summoner_spells": [
                    {"ids":[4,12],"win":52,"play":100,"pick_rate":0.81},
                    {"ids":[4,14],"win":53,"play":20,"pick_rate":0.16},
                    {"ids":[12,14],"win":10,"play":2,"pick_rate":0.01},
                    {"ids":[3,4],"win":8,"play":2,"pick_rate":0.005},
                    {"ids":[3,12],"win":1,"play":1,"pick_rate":0.001}
                ],
                "starter_items": [
                    {"ids":[1056,2003,2003],"win":50,"play":100,"pick_rate":0.76},
                    {"ids":[1054,2003],"win":40,"play":20,"pick_rate":0.14},
                    {"ids":[1120,2003],"win":10,"play":8,"pick_rate":0.08}
                ],
                "boots": [
                    {"ids":[3047],"win":50,"play":60,"pick_rate":0.62},
                    {"ids":[3111],"win":40,"play":30,"pick_rate":0.27},
                    {"ids":[3020],"win":20,"play":10,"pick_rate":0.06},
                    {"ids":[3158],"win":10,"play":4,"pick_rate":0.03},
                    {"ids":[3009],"win":4,"play":1,"pick_rate":0.01}
                ],
                "core_items": [
                    {"ids":[3068,3075,3110],"win":59,"play":100,"pick_rate":0.09},
                    {"ids":[3076,3068,3075,3110],"win":60,"play":50,"pick_rate":0.05},
                    {"ids":[3050,3190],"win":35,"play":20,"pick_rate":0.02}
                ],
                "skill_masteries": [{
                    "ids":["Q","E","W"],"play":90,"win":60,"pick_rate":0.72,
                    "builds":[{"order":["Q","E","W","Q","Q","R"],"play":40,"win":22,"pick_rate":0.52}]
                }],
                "rune_pages": [
                    {"primary_page_id":8200,"secondary_page_id":8400,"play":80,"win":42,"pick_rate":0.60,
                     "builds":[{"primary_page_id":8200,"secondary_page_id":8400,"primary_rune_ids":[8229],"secondary_rune_ids":[8444],"stat_mod_ids":[5008],"play":50,"win":26,"pick_rate":0.78}]},
                    {"primary_page_id":8400,"secondary_page_id":8200,"play":20,"win":10,"pick_rate":0.16,"builds":[]},
                    {"primary_page_id":8200,"secondary_page_id":8300,"play":15,"win":8,"pick_rate":0.15,"builds":[]},
                    {"primary_page_id":8200,"secondary_page_id":8100,"play":4,"win":2,"pick_rate":0.02,"builds":[]},
                    {"primary_page_id":8200,"secondary_page_id":8000,"play":1,"win":1,"pick_rate":0.01,"builds":[]}
                ],
                "counters": [
                    {"champion_id":235,"play":200,"win":80},
                    {"champion_id":21,"play":150,"win":120},
                    {"champion_id":1,"play":10,"win":5},
                    {"champion_id":999,"play":40,"win":30}
                ]
            }
        }"#;
        let value: Value = serde_json::from_str(text).unwrap();
        let detail = detail_from_value(&value, "kr", "gold_plus", "16.23", "top", 497, &catalog).unwrap();
        assert_eq!(detail.spells.len(), 4);
        assert!((detail.spells[1].pick_rate - 0.16).abs() < 0.001);
        assert!((detail.spells[3].pick_rate - 0.005).abs() < 0.0001);
        assert_eq!(detail.starters.len(), 2);
        assert_eq!(detail.starters[0].items[1].count, 2);
        assert_eq!(detail.boots.len(), 5);
        assert!((detail.boots[3].pick_rate - 0.03).abs() < 0.001);
        assert!((detail.boots[4].pick_rate - 0.01).abs() < 0.001);
        assert_eq!(detail.cores.len(), 3);
        assert_eq!(detail.cores[0].items.len(), 3);
        assert_eq!(detail.cores[0].items[0].id, 3068);
        assert_eq!(detail.cores[1].items.len(), 4);
        assert_eq!(detail.cores[1].items[0].id, 3076);
        assert_eq!(detail.cores[2].items.len(), 2);
        assert_eq!(detail.skill.unwrap().priority, vec!["R", "Q", "E", "W"]);
        assert_eq!(detail.matchups.len(), 3);
        assert_eq!(detail.matchups[0].name, "세나");
        assert!((detail.matchups[0].win_rate - 0.4).abs() < 0.001);
        assert_eq!(detail.matchups[0].games, 200);
        assert_eq!(detail.matchups[1].id, 21);
        assert!((detail.matchups[2].win_rate - 0.5).abs() < 0.001);
        assert_eq!(detail.runes.len(), 4);
        assert_eq!(detail.runes[0].primary_name, "마법");
        assert_eq!(detail.runes[0].sub_name, "결의");
        assert!((detail.runes[0].pick_rate - 0.60).abs() < 0.001);
        assert_eq!(detail.runes[0].games, 80);
        assert_eq!(detail.runes[0].perk_ids, vec![8229, 8444, 5008]);
        assert!(detail.runes[0].primary_rows[0][0].selected);
        assert!(!detail.runes[0].primary_rows[0][1].selected);
        assert_eq!(detail.runes[0].secondary_rows.len(), 1);
        assert_eq!(detail.runes[0].secondary_rows[0][0].id, 8444);
        assert!(detail.runes[0].shard_rows[0][0].selected);
        assert!(!detail.runes[0].shard_rows[0][1].selected);
        assert!(detail.runes[0].shard_rows[1][1].image_url.contains("perkShard/5010.png"));
        assert!(detail.runes[0].shard_rows[2][0].image_url.contains("perkShard/5011.png"));
        assert!(detail.runes[0].shard_rows[2][1].image_url.contains("perkShard/5013.png"));
        assert!(detail.runes[0].shard_rows[2][2].image_url.contains("perkShard/5001.png"));
        assert_eq!(detail.runes[0].shard_rows[2][2].description, "체력 +10~180 (레벨에 비례)");
        assert_eq!(detail.runes[3].sub_name, "지배");
    }

    #[test]
    fn reads_fourth_and_fifth_items_from_the_build_page() {
        let catalog = catalog();
        let markdown = r#"
## 핵심 빌드
| 핵심 빌드 | 픽률 | 게임 | 승률 |
| 지크의 융합 | 9.16% | 6,577 | 59.31% |

## 네번째 아이템
| 네번째 아이템 | 게임 | 승률 |
| --- | --- | --- |
| 지크의 융합 | 9,047 | 60.12% |
| 없는 아이템 | 100 | 50.00% |
| 강철의 솔라리 펜던트 | 6,286 | 60.67% |

## 다섯번째 아이템
| 다섯번째 아이템 | 게임 | 승률 |
| 체력 물약 | 1,547 | 56.63% |

## 여섯번째 아이템
| 여섯번째 아이템 | 게임 | 승률 |
| 명석함의 아이오니아 장화 | 49 | 77.55% |
"#;
        let mut catalog = catalog;
        catalog.items.insert(
            223050,
            ItemInfo {
                name: "지크의 융합".to_string(),
                image_url: "https://example.test/item/223050.png".to_string(),
                support: false,
                rift: false,
                gold: 0,
                stats: Vec::new(),
                effect: String::new(),
            },
        );
        catalog.items.insert(
            323050,
            ItemInfo {
                name: "지크의 융합".to_string(),
                image_url: "https://example.test/item/323050.png".to_string(),
                support: false,
                rift: true,
                gold: 0,
                stats: Vec::new(),
                effect: String::new(),
            },
        );
        let fourth = slot_items(markdown, "네번째 아이템", &catalog);
        assert_eq!(fourth.len(), 2);
        assert_eq!(fourth[0].item.id, 3050);
        assert_eq!(fourth[0].games, 9047);
        assert!((fourth[0].win_rate - 0.6012).abs() < 0.0001);
        assert_eq!(fourth[1].item.id, 3190);
        let fifth = slot_items(markdown, "다섯번째 아이템", &catalog);
        assert_eq!(fifth.len(), 1);
        assert_eq!(fifth[0].item.name, "체력 물약");
        assert!(fourth[0].item.image_url.contains("item/3050.png"));
    }

    #[test]
    fn reads_item_stats_for_the_tooltip() {
        let description = "<mainText><stats>체력 <attention>350</attention><br>방어력 <attention>45</attention><br>마법 저항력 <attention>45</attention></stats><br><br><passive>공허 태생의 저항력</passive><br>챔피언과 5초 이상 전투를 벌이면 추가 <scaleArmor>방어력</scaleArmor> 및 <scaleMR>마법 저항력</scaleMR>이 30% 증가합니다.</mainText>";
        let stats = item_stats(description);
        assert_eq!(stats.len(), 3);
        assert_eq!(stats[0].label, "체력");
        assert_eq!(stats[0].value, "350");
        assert_eq!(stats[2].label, "마법 저항력");
        let effect = item_effect(description);
        assert!(effect.starts_with("<strong>공허 태생의 저항력</strong>\n"));
        assert!(effect.contains("<span class=\"armor\">방어력</span>"));
        assert!(effect.contains("<span class=\"mr\">마법 저항력</span>이 30% 증가합니다."));
        assert!(!effect.contains("<scale"));
    }

    #[test]
    fn reads_skill_icons_from_the_champion_file() {
        let text = r#"{"data":{"Rakan":{"spells":[
            {"name":"빛나는 깃털","description":"요약","tooltip":"깃털이 <magicDamage>{{ damage }}의 마법 피해</magicDamage>를 입힙니다.","image":{"full":"RakanQ.png"}},
            {"name":"웅장한 입당","description":"라칸이 돌진합니다.","image":{"full":"RakanW.png"}},
            {"name":"전투의 춤","description":"라칸이 춤춥니다.","image":{"full":"RakanE.png"}},
            {"name":"장의 도착","description":"라칸이 도약합니다.","image":{"full":"RakanR.png"}}
        ]}}}"#;
        let value: Value = serde_json::from_str(text).unwrap();
        let skills = parse_champion_skills(&value, "Rakan", "16.23.1", None);
        assert_eq!(skills.len(), 4);
        assert_eq!(skills[0].letter, "Q");
        assert_eq!(skills[0].name, "빛나는 깃털");
        assert!(skills[0].image_url.contains("spell/RakanQ.png"));
        assert!(skills[0].description.contains("<span class=\"magic\">의 마법 피해</span>"));
        assert!(!skills[0].description.contains('?'));
        assert!(!skills[0].description.contains("요약"));
        assert!(skills[1].description.contains("돌진"));
        assert_eq!(skills[3].letter, "R");
        assert_eq!(skills[3].name, "장의 도착");
    }

    #[test]
    fn writes_rank_formulas_into_the_skill_tooltip() {
        let champion = r#"{"data":{"Malphite":{"spells":[
            {"id":"SeismicShard","name":"지진의 파편","maxrank":5,"costBurn":"70/75/80/85/90","cooldownBurn":"8","tooltip":"말파이트가 <magicDamage>{{ qdamagecalc }}의 마법 피해</magicDamage>를 입히며 {{ slowduration }}초 동안 {{ speedsteal }}% 둔화시킵니다.{{ spellmodifierdescriptionappend }}","image":{"full":"SeismicShard.png"}},
            {"id":"Obduracy","name":"천둥소리","maxrank":5,"costBurn":"30/35/40/45/50","cooldownBurn":"10/9.5/9/8.5/8","tooltip":"<scaleArmor>{{ bonusarmorpassive*100 }}%의 방어력(%i:scaleArmor%{{ f1 }})</scaleArmor>을 얻고 <physicalDamage>{{ totalbonusdamage }}의 물리 피해</physicalDamage>를 입힙니다.","image":{"full":"Obduracy.png"}},
            {"id":"Landslide","name":"지면 강타","maxrank":5,"costBurn":"0","cooldownBurn":"0","tooltip":"설명","image":{"full":"Landslide.png"}},
            {"id":"UFSlash","name":"멈출 수 없는 힘","maxrank":3,"costBurn":"100","cooldownBurn":"130/115/100","tooltip":"설명","image":{"full":"UFSlash.png"}}
        ]}}}"#;
        let bin = r#"{
            "q":{"mScriptName":"SeismicShard","mSpell":{
                "DataValues":[
                    {"name":"BaseDamage","values":[20,70,120,170,220,270,320]},
                    {"name":"SlowDuration","values":[3,3,3,3,3,3,3]},
                    {"name":"SpeedSteal","values":[20,20,25,30,35,40,45]}
                ],
                "mSpellCalculations":{"QDamageCalc":{"mFormulaParts":[
                    {"__type":"NamedDataValueCalculationPart","mDataValue":"BaseDamage"},
                    {"__type":"StatByCoefficientCalculationPart","mCoefficient":0.6000000238418579}
                ]}}
            }},
            "w":{"mScriptName":"Obduracy","mSpell":{
                "DataValues":[
                    {"name":"BonusArmorPassive","values":[0.05,0.1,0.15,0.2,0.25,0.3,0.35]},
                    {"name":"ThunderclapBaseDamage","values":[20,30,40,50,60,70,80]},
                    {"name":"ThunderclapBaseDamageAPRatio","values":[0.2,0.2,0.2,0.2,0.2,0.2,0.2]},
                    {"name":"ThunderclapBaseDamageArmorRatio","values":[0.15,0.15,0.15,0.15,0.15,0.15,0.15]}
                ],
                "mSpellCalculations":{"TotalBonusDamage":{"mFormulaParts":[
                    {"__type":"NamedDataValueCalculationPart","mDataValue":"ThunderclapBaseDamage"},
                    {"__type":"StatByNamedDataValueCalculationPart","mDataValue":"ThunderclapBaseDamageAPRatio"},
                    {"__type":"StatByNamedDataValueCalculationPart","mStat":1,"mDataValue":"ThunderclapBaseDamageArmorRatio"}
                ]}}
            }}
        }"#;
        let skills = parse_champion_skills(
            &serde_json::from_str(champion).unwrap(),
            "Malphite",
            "16.23.1",
            Some(&serde_json::from_str(bin).unwrap()),
        );
        let q = &skills[0].description;
        assert!(q.contains("(70/120/170/220/270 + 주문력 60%)의 마법 피해"));
        assert!(q.contains("3초 동안 (20/25/30/35/40)% 둔화"));
        assert!(!q.contains('?'));
        assert_eq!(skills[0].cost, "70/75/80/85/90");
        assert_eq!(skills[0].cooldown, "8");
        let w = &skills[1].description;
        assert!(w.contains("(10/15/20/25/30)%의 방어력"));
        assert!(!w.contains("()"));
        assert!(w.contains("(30/40/50/60/70 + 주문력 20% + 방어력 15%)"));
        assert_eq!(skills[1].cooldown, "10/9.5/9/8.5/8");
        assert!(skills[2].cost.is_empty());
        assert!(skills[2].cooldown.is_empty());
        assert_eq!(skills[3].cooldown, "130/115/100");
    }

    #[test]
    fn maps_lane_names() {
        assert_eq!(api_position("utility").unwrap(), "support");
        assert_eq!(api_position("bottom").unwrap(), "adc");
        assert!(api_position("").is_err());
    }
}
