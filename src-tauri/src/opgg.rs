use std::collections::{HashMap, HashSet};

use futures_util::stream::{self, StreamExt};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[allow(dead_code)]
const MCP_URL: &str = "https://mcp-api.op.gg/mcp";
pub(crate) const CLIENT_APP: &str = "LoL Companion/0.1.0";

#[allow(dead_code)]
const LANES: &[(&str, &str)] = &[
    ("Top", "top"),
    ("Jungle", "jungle"),
    ("Mid", "mid"),
    ("Adc", "adc"),
    ("Support", "support"),
];

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChampionAnalysis {
    pub region: String,
    pub tier: String,
    pub patch: String,
    pub patches: Vec<String>,
    pub lanes: Vec<LaneChampions>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnalysisQuery {
    pub region: String,
    pub tier: String,
    pub patch: String,
}

const REGIONS: &[&str] = &[
    "global", "na", "me", "euw", "eune", "oce", "kr", "jp", "br", "las", "lan", "ru", "tr",
    "sea", "tw", "vn",
];

const TIERS: &[&str] = &[
    "all",
    "challenger",
    "grandmaster",
    "master_plus",
    "master",
    "diamond_plus",
    "diamond",
    "emerald_plus",
    "emerald",
    "platinum_plus",
    "platinum",
    "gold_plus",
    "gold",
    "silver",
    "bronze",
    "iron",
];

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LaneChampions {
    pub id: String,
    pub champions: Vec<ChampionRow>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameLengthBar {
    pub minutes: i64,
    pub win_rate: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChampionGameLengths {
    pub key: String,
    pub game_lengths: Vec<GameLengthBar>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChampionRow {
    pub key: String,
    pub name: String,
    pub image_url: String,
    pub win_rate: f64,
    pub pick_rate: f64,
    pub ban_rate: f64,
    pub tier: i64,
    pub rank: i64,
    pub game_lengths: Vec<GameLengthBar>,
}

pub async fn ranked_lane_meta(query: &AnalysisQuery) -> Result<ChampionAnalysis, String> {
    let region = known_choice(&query.region, REGIONS, "서버")?;
    let tier = known_choice(&query.tier, TIERS, "티어")?;
    let patch = known_patch(&query.patch)?;
    let http = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .user_agent(CLIENT_APP)
        .build()
        .map_err(|err| err.to_string())?;
    let mut tasks = Vec::new();
    for id in ["top", "jungle", "mid", "adc", "support"] {
        let http = http.clone();
        let region = region.clone();
        let tier = tier.clone();
        let patch = patch.clone();
        let id = id.to_string();
        tasks.push(async move {
            let text = fetch_lane(&http, &region, &tier, &patch, &id).await?;
            let champions = parse_ranked_rows(&text)?;
            Ok::<_, String>((id, text, champions))
        });
    }
    let fetched = futures_util::future::try_join_all(tasks).await?;
    let patches = fetched
        .iter()
        .find_map(|(_, text, _)| {
            let versions = parse_versions(text);
            if versions.is_empty() {
                None
            } else {
                Some(versions)
            }
        })
        .unwrap_or_default();
    let resolved_patch = if patch.is_empty() {
        patches.first().cloned().unwrap_or_default()
    } else {
        patch
    };
    let mut patches = patches;
    if !resolved_patch.is_empty() && !patches.contains(&resolved_patch) {
        patches.insert(0, resolved_patch.clone());
    }
    let lanes = fetched
        .into_iter()
        .map(|(id, _, champions)| LaneChampions { id, champions })
        .collect();
    Ok(ChampionAnalysis {
        region,
        tier,
        patch: resolved_patch,
        patches,
        lanes,
    })
}

pub(crate) fn checked_query(
    region: &str,
    tier: &str,
    patch: &str,
) -> Result<AnalysisQuery, String> {
    Ok(AnalysisQuery {
        region: known_choice(region, REGIONS, "서버")?,
        tier: known_choice(tier, TIERS, "티어")?,
        patch: known_patch(patch)?,
    })
}

fn known_choice(value: &str, allowed: &[&str], label: &str) -> Result<String, String> {
    allowed
        .iter()
        .find(|item| **item == value)
        .map(|item| (*item).to_string())
        .ok_or_else(|| format!("{label}를 확인하지 못했습니다."))
}

fn known_patch(value: &str) -> Result<String, String> {
    if value.is_empty()
        || (value.len() <= 8
            && value
                .chars()
                .all(|ch| ch.is_ascii_digit() || ch == '.')
            && value.contains('.'))
    {
        Ok(value.to_string())
    } else {
        Err("패치를 확인하지 못했습니다.".to_string())
    }
}

async fn fetch_lane(
    http: &reqwest::Client,
    region: &str,
    tier: &str,
    patch: &str,
    position: &str,
) -> Result<String, String> {
    let mut url = format!(
        "https://op.gg/ko/lol/champions?region={region}&position={position}&tier={tier}"
    );
    if !patch.is_empty() {
        url.push_str("&patch=");
        url.push_str(patch);
    }
    let response = http
        .get(url)
        .header("accept", "text/x-component")
        .header("rsc", "1")
        .send()
        .await
        .map_err(|err| err.to_string())?;
    if !response.status().is_success() {
        return Err("OP.GG 조회에 실패했습니다.".to_string());
    }
    response
        .text()
        .await
        .map_err(|err| err.to_string())
}

fn parse_ranked_rows(text: &str) -> Result<Vec<ChampionRow>, String> {
    let at = text
        .find("positionWinRate")
        .ok_or_else(|| "챔피언 분석 응답을 읽지 못했습니다.".to_string())?;
    let key = text[..at]
        .rfind("\"data\":[")
        .ok_or_else(|| "챔피언 분석 응답을 읽지 못했습니다.".to_string())?;
    let start = key + "\"data\":".len();
    let array = json_array_at(text, start)
        .ok_or_else(|| "챔피언 분석 응답을 읽지 못했습니다.".to_string())?;
    let values: Vec<Value> =
        serde_json::from_str(array).map_err(|_| "챔피언 분석 응답을 읽지 못했습니다.".to_string())?;
    let mut champions = values.iter().filter_map(row_from_ranked).collect::<Vec<_>>();
    champions.sort_by_key(|row| row.rank);
    let mut seen = HashSet::new();
    champions.retain(|row| seen.insert(row.name.clone()));
    Ok(champions)
}

fn row_from_ranked(value: &Value) -> Option<ChampionRow> {
    let name = value.get("name")?.as_str()?.to_string();
    let image = value.get("image_url")?.as_str().unwrap_or("");
    Some(ChampionRow {
        key: value.get("key")?.as_str()?.to_string(),
        name,
        image_url: portrait_url(image),
        win_rate: value.get("positionWinRate")?.as_f64()? / 100.0,
        pick_rate: value.get("positionPickRate")?.as_f64()? / 100.0,
        ban_rate: value.get("positionBanRate")?.as_f64()? / 100.0,
        tier: value.get("positionTier")?.as_i64()?,
        rank: value.get("positionRank")?.as_i64()?,
        game_lengths: Vec::new(),
    })
}

pub async fn lane_game_lengths(
    query: &AnalysisQuery,
    position: &str,
    champions: &[String],
) -> Result<Vec<ChampionGameLengths>, String> {
    let region = known_choice(&query.region, REGIONS, "서버")?;
    let tier = known_choice(&query.tier, TIERS, "티어")?;
    let patch = known_patch(&query.patch)?;
    if !["top", "jungle", "mid", "adc", "support"].contains(&position) {
        return Err("라인을 확인하지 못했습니다.".to_string());
    }
    let champions: Vec<String> = champions
        .iter()
        .filter(|key| known_champion_key(key))
        .take(80)
        .cloned()
        .collect();
    let http = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(12))
        .user_agent(CLIENT_APP)
        .build()
        .map_err(|err| err.to_string())?;
    let fetched = stream::iter(champions)
        .map(|key| {
            let http = http.clone();
            let region = region.clone();
            let tier = tier.clone();
            let patch = patch.clone();
            let position = position.to_string();
            async move {
                let game_lengths =
                    fetch_game_lengths(&http, &region, &tier, &patch, &position, &key).await;
                ChampionGameLengths { key, game_lengths }
            }
        })
        .buffer_unordered(8)
        .collect()
        .await;
    Ok(fetched)
}

fn known_champion_key(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 20
        && value
            .chars()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit())
}

async fn fetch_game_lengths(
    http: &reqwest::Client,
    region: &str,
    tier: &str,
    patch: &str,
    position: &str,
    key: &str,
) -> Vec<GameLengthBar> {
    let mut url = format!(
        "https://lol-api-champion.op.gg/api/{region}/champions/ranked/{key}/{position}?tier={tier}&hl=ko_KR"
    );
    if !patch.is_empty() {
        url.push_str("&version=");
        url.push_str(patch);
    }
    let Ok(response) = http.get(url).header("accept", "application/json").send().await else {
        return Vec::new();
    };
    if !response.status().is_success() {
        return Vec::new();
    }
    let Ok(text) = response.text().await else {
        return Vec::new();
    };
    parse_game_lengths(&text)
}

fn parse_game_lengths(text: &str) -> Vec<GameLengthBar> {
    let Ok(value) = serde_json::from_str::<Value>(text) else {
        return Vec::new();
    };
    let Some(list) = value.pointer("/data/game_lengths").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut bars = list
        .iter()
        .filter_map(|item| {
            Some(GameLengthBar {
                minutes: item.get("game_length")?.as_i64()?,
                win_rate: item.get("rate")?.as_f64()?,
            })
        })
        .collect::<Vec<_>>();
    bars.sort_by_key(|bar| bar.minutes);
    bars
}

pub(crate) fn portrait_url(raw: &str) -> String {
    if raw.is_empty() || raw.contains("c_crop,") {
        return raw.to_string();
    }
    let separator = if raw.contains('?') { '&' } else { '?' };
    format!(
        "{raw}{separator}image=c_crop,h_103,w_103,x_9,y_9/q_auto:good,f_png,w_160,h_160"
    )
}

fn parse_versions(text: &str) -> Vec<String> {
    let marker = "\"versions\":";
    let mut from = 0;
    while let Some(relative) = text[from..].find(marker) {
        let index = from + relative + marker.len();
        if let Some(array) = json_array_at(text, index) {
            if let Ok(versions) = serde_json::from_str::<Vec<String>>(array) {
                let versions: Vec<String> = versions
                    .into_iter()
                    .filter(|version| known_patch(version).is_ok() && !version.is_empty())
                    .collect();
                if !versions.is_empty() {
                    return versions;
                }
            }
        }
        from = index;
    }
    patch_from_portrait(text).into_iter().collect()
}

fn patch_from_portrait(text: &str) -> Option<String> {
    let marker = "/lol/";
    let mut from = 0;
    while let Some(relative) = text[from..].find(marker) {
        let start = from + relative + marker.len();
        let rest = &text[start..];
        let end = rest.find('/').unwrap_or(rest.len());
        let version = &rest[..end];
        if let Some(patch) = version.rsplit_once('.') {
            if known_patch(patch.0).is_ok() {
                return Some(patch.0.to_string());
            }
        }
        from = start;
    }
    None
}

fn json_array_at(text: &str, mut start: usize) -> Option<&str> {
    let bytes = text.as_bytes();
    while start < bytes.len() && bytes[start].is_ascii_whitespace() {
        start += 1;
    }
    if start >= bytes.len() || bytes[start] != b'[' {
        return None;
    }
    let mut depth = 0;
    let mut in_string = false;
    let mut escape = false;
    for (offset, byte) in bytes[start..].iter().enumerate() {
        if in_string {
            if escape {
                escape = false;
                continue;
            }
            if *byte == b'\\' {
                escape = true;
                continue;
            }
            if *byte == b'"' {
                in_string = false;
            }
            continue;
        }
        match *byte {
            b'"' => in_string = true,
            b'[' => depth += 1,
            b']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(&text[start..=start + offset]);
                }
            }
            _ => {}
        }
    }
    None
}

#[allow(dead_code)]
fn parse_position(text: &str) -> Result<Vec<ChampionRow>, String> {
    let class_name = LANES
        .iter()
        .map(|(name, _)| *name)
        .find(|name| text.contains(&format!("class {name}:")))
        .ok_or_else(|| "챔피언 분석 응답을 읽지 못했습니다.".to_string())?;
    let fields = field_order(text, class_name)
        .ok_or_else(|| "챔피언 분석 응답을 읽지 못했습니다.".to_string())?;
    Ok(rows_for(text, class_name, &fields))
}

fn field_order(text: &str, class_name: &str) -> Option<Vec<String>> {
    let marker = format!("class {class_name}: ");
    let start = text.find(&marker)? + marker.len();
    let rest = &text[start..];
    let end = rest.find('\n').unwrap_or(rest.len());
    let fields: Vec<String> = rest[..end]
        .split(',')
        .map(|field| field.trim().to_string())
        .filter(|field| !field.is_empty())
        .collect();
    if fields.is_empty() { None } else { Some(fields) }
}

#[allow(dead_code)]
fn rows_for(text: &str, class_name: &str, fields: &[String]) -> Vec<ChampionRow> {
    call_values(text, class_name)
        .into_iter()
        .filter(|values| values.len() == fields.len())
        .filter_map(|values| {
            let mapped: HashMap<_, _> = fields.iter().cloned().zip(values).collect();
            row_from_map(mapped)
        })
        .collect()
}

fn call_values(text: &str, class_name: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut from = 0;
    while let Some(index) = find_call(&text[from..], class_name) {
        let start = from + index + class_name.len() + 1;
        let Some((values, consumed)) = parse_args(&text[start..]) else {
            break;
        };
        from = start + consumed;
        rows.push(values);
    }
    rows
}

fn find_call(text: &str, class_name: &str) -> Option<usize> {
    let needle = format!("{class_name}(");
    let mut from = 0;
    while let Some(relative) = text[from..].find(&needle) {
        let index = from + relative;
        let boundary = text[..index]
            .chars()
            .next_back()
            .is_none_or(|ch| !ch.is_ascii_alphanumeric());
        if boundary {
            return Some(index);
        }
        from = index + needle.len();
    }
    None
}

fn parse_args(input: &str) -> Option<(Vec<String>, usize)> {
    let mut values = Vec::new();
    let mut index = 0;
    let chars: Vec<char> = input.chars().collect();
    while index < chars.len() {
        while index < chars.len() && (chars[index] == ' ' || chars[index] == ',') {
            index += 1;
        }
        if index >= chars.len() {
            return None;
        }
        if chars[index] == ')' {
            return Some((values, byte_len(&chars[..=index])));
        }
        if chars[index] == '"' {
            index += 1;
            let mut value = String::new();
            while index < chars.len() {
                let ch = chars[index];
                index += 1;
                if ch == '\\' && index < chars.len() {
                    value.push(chars[index]);
                    index += 1;
                    continue;
                }
                if ch == '"' {
                    break;
                }
                value.push(ch);
            }
            values.push(value);
            continue;
        }
        let start = index;
        while index < chars.len() && chars[index] != ',' && chars[index] != ')' {
            index += 1;
        }
        values.push(chars[start..index].iter().collect::<String>().trim().to_string());
    }
    None
}

fn byte_len(chars: &[char]) -> usize {
    chars.iter().map(|ch| ch.len_utf8()).sum()
}

#[allow(dead_code)]
fn row_from_map(map: HashMap<String, String>) -> Option<ChampionRow> {
    Some(ChampionRow {
        key: String::new(),
        name: map.get("champion")?.clone(),
        image_url: String::new(),
        win_rate: map.get("win_rate")?.parse().ok()?,
        pick_rate: map.get("pick_rate")?.parse().ok()?,
        ban_rate: map.get("ban_rate")?.parse().ok()?,
        tier: map.get("tier")?.parse().ok()?,
        rank: map.get("rank")?.parse().ok()?,
        game_lengths: Vec::new(),
    })
}

#[allow(dead_code)]
async fn champion_icons(
    http: &reqwest::Client,
    session: &str,
) -> Result<HashMap<String, String>, String> {
    let text = mcp_tool(
        http,
        session,
        "lol_list_champions",
        json!({
            "lang": "ko_KR",
            "client_app": CLIENT_APP,
            "desired_output_fields": ["data.champions[].{key,name}"]
        }),
    )
    .await?;
    Ok(parse_champion_icons(&text))
}

fn parse_champion_icons(text: &str) -> HashMap<String, String> {
    let Some(fields) = field_order(text, "Champion") else {
        return HashMap::new();
    };
    let mut icons = HashMap::new();
    for values in call_values(text, "Champion") {
        if values.len() != fields.len() {
            continue;
        }
        let mapped: HashMap<_, _> = fields.iter().cloned().zip(values).collect();
        let (Some(key), Some(name)) = (mapped.get("key"), mapped.get("name")) else {
            continue;
        };
        if key.is_empty() || name.is_empty() {
            continue;
        }
        icons.insert(name.clone(), key.clone());
        let compact = name.replace(' ', "");
        icons.entry(compact).or_insert_with(|| key.clone());
    }
    icons
}

#[allow(dead_code)]
fn icon_key<'a>(icons: &'a HashMap<String, String>, name: &str) -> Option<&'a str> {
    icons
        .get(name)
        .or_else(|| icons.get(&name.replace(' ', "")))
        .map(String::as_str)
}

#[allow(dead_code)]
fn icon_url(version: &str, key: &str) -> String {
    format!(
        "https://opgg-static.akamaized.net/meta/images/lol/{version}/champion/{key}.png?image=c_crop,h_103,w_103,x_9,y_9/q_auto:good,f_png,w_160,h_160&v=1623"
    )
}

#[allow(dead_code)]
async fn patch_version(http: &reqwest::Client) -> String {
    let Ok(response) = http
        .get("https://ddragon.leagueoflegends.com/api/versions.json")
        .send()
        .await
    else {
        return "16.23.1".to_string();
    };
    response
        .json::<Vec<String>>()
        .await
        .ok()
        .and_then(|versions| versions.into_iter().next())
        .filter(|version| !version.is_empty())
        .unwrap_or_else(|| "16.23.1".to_string())
}

#[allow(dead_code)]
async fn mcp_tool(
    http: &reqwest::Client,
    session: &str,
    name: &str,
    arguments: Value,
) -> Result<String, String> {
    let response = http
        .post(MCP_URL)
        .header("accept", "application/json, text/event-stream")
        .header("mcp-session-id", session)
        .json(&json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {
                "name": name,
                "arguments": arguments
            }
        }))
        .send()
        .await
        .map_err(|err| err.to_string())?;
    let body: Value = response.json().await.map_err(|err| err.to_string())?;
    if body.get("error").is_some() {
        return Err("OP.GG 조회에 실패했습니다.".to_string());
    }
    body.pointer("/result/content/0/text")
        .and_then(Value::as_str)
        .map(str::to_string)
        .ok_or_else(|| "OP.GG 응답이 비어 있습니다.".to_string())
}

#[allow(dead_code)]
async fn initialize(http: &reqwest::Client) -> Result<String, String> {
    let response = http
        .post(MCP_URL)
        .header("accept", "application/json, text/event-stream")
        .json(&json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": { "name": "LoL Companion", "version": "0.1.0" }
            }
        }))
        .send()
        .await
        .map_err(|err| err.to_string())?;
    let session = response
        .headers()
        .get("mcp-session-id")
        .and_then(|value| value.to_str().ok())
        .map(str::to_string)
        .ok_or_else(|| "OP.GG 세션을 열지 못했습니다.".to_string())?;
    let _ = http
        .post(MCP_URL)
        .header("accept", "application/json, text/event-stream")
        .header("mcp-session-id", &session)
        .json(&json!({
            "jsonrpc": "2.0",
            "method": "notifications/initialized"
        }))
        .send()
        .await;
    Ok(session)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ranked_lane_rows() {
        let text = "\
class Top: champion,win_rate,pick_rate,ban_rate,tier,rank
Top(\"말파이트\",0.51,0.07,0.18,1,1),Top(\"문도 박사\",0.50,0.04,0.02,3,2)
";
        let champions = parse_position(text).unwrap();
        assert_eq!(champions[0].name, "말파이트");
        assert_eq!(champions[0].tier, 1);
        assert_eq!(champions[0].rank, 1);
        assert!((champions[0].win_rate - 0.51).abs() < 0.001);
        assert_eq!(champions[1].name, "문도 박사");
    }

    #[test]
    fn maps_korean_names_to_icon_keys() {
        let text = r#"class Champion: key,name
Champion("Malphite","말파이트"),Champion("MonkeyKing","오공")
"#;
        let icons = parse_champion_icons(text);
        assert_eq!(icon_key(&icons, "말파이트"), Some("Malphite"));
        assert_eq!(icon_key(&icons, "오공"), Some("MonkeyKing"));
        let url = icon_url("16.23.1", "Malphite");
        assert!(url.contains("/16.23.1/champion/Malphite.png?image=c_crop,h_103,w_103,x_9,y_9/"));
        assert!(url.contains("w_160,h_160"));
    }

    #[test]
    fn parses_filtered_ranked_page() {
        let text = r#"{"data":[{"key":"malphite","name":"말파이트","image_url":"https://opgg-static.akamaized.net/meta/images/lol/16.23.1/champion/Malphite.png","positionWinRate":51.6635,"positionPickRate":6.49263,"positionBanRate":15.5672,"positionTier":1,"positionRank":1}],"versions":["16.23","16.22"]}"#;
        let champions = parse_ranked_rows(text).unwrap();
        assert_eq!(champions[0].key, "malphite");
        assert_eq!(champions[0].name, "말파이트");
        assert_eq!(champions[0].tier, 1);
        assert_eq!(champions[0].rank, 1);
        assert!(champions[0].game_lengths.is_empty());
        assert!((champions[0].win_rate - 0.516635).abs() < 0.00001);
        assert!(champions[0].image_url.contains("c_crop,h_103,w_103,x_9,y_9"));
        assert_eq!(parse_versions(text), vec!["16.23", "16.22"]);
        let referenced = r#""versions":"$1a:props:versions","versions":["16.23","16.22"]"#;
        assert_eq!(parse_versions(referenced), vec!["16.23", "16.22"]);
        let portrait = "https://opgg-static.akamaized.net/meta/images/lol/16.23.1/champion/Malphite.png";
        assert_eq!(parse_versions(portrait), vec!["16.23"]);
        assert!(known_patch("16.23").is_ok());
        assert!(known_patch("latest").is_err());
    }

    #[test]
    fn parses_game_length_win_rates() {
        let text = r#"{"data":{"game_lengths":[{"game_length":40,"rate":0.483627,"average":0.5,"rank":47},{"game_length":0,"rate":0.512981,"average":0.5,"rank":18},{"game_length":25,"rate":0.535977}]}}"#;
        let bars = parse_game_lengths(text);
        assert_eq!(bars.len(), 3);
        assert_eq!(bars[0].minutes, 0);
        assert!((bars[0].win_rate - 0.512981).abs() < 0.000001);
        assert_eq!(bars[1].minutes, 25);
        assert_eq!(bars[2].minutes, 40);
        assert!(parse_game_lengths("{}").is_empty());
    }
}
