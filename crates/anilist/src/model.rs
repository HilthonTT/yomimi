use anyhow::Context;
use serde::Deserialize;
use serde_json::Value;
use yomimi_core::{
    CustomList, LibraryEntry, ListStatus, MediaDetails, MediaKind, MediaSummary, Title,
};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawMedia {
    pub id: i64,
    pub id_mal: Option<i64>,
    #[serde(rename = "type")]
    pub kind: Option<String>,
    pub title: Option<Title>,
    pub cover_image: Option<RawCover>,
    pub banner_image: Option<String>,
    pub episodes: Option<i64>,
    pub chapters: Option<i64>,
    pub status: Option<String>,
    pub format: Option<String>,
    pub average_score: Option<i64>,
    pub season_year: Option<i64>,
    pub start_date: Option<RawDate>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RawCover {
    pub extra_large: Option<String>,
    pub large: Option<String>,
    pub color: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct RawDate {
    pub year: Option<i64>,
}

pub fn to_summary(v: &Value) -> anyhow::Result<MediaSummary> {
    let raw: RawMedia =
        serde_json::from_value(v.clone()).context("unexpected AniList media shape")?;
    let kind = raw
        .kind
        .as_deref()
        .and_then(MediaKind::parse)
        .unwrap_or(MediaKind::Anime);
    let cover = raw.cover_image.as_ref();
    Ok(MediaSummary {
        id: raw.id,
        kind,
        title: raw.title.unwrap_or_default(),
        cover: cover.and_then(|c| c.extra_large.clone().or_else(|| c.large.clone())),
        color: cover.and_then(|c| c.color.clone()),
        banner: raw.banner_image,
        episodes: raw.episodes,
        chapters: raw.chapters,
        status: raw.status,
        format: raw.format,
        score: raw.average_score,
        year: raw.season_year.or(raw.start_date.and_then(|d| d.year)),
    })
}

pub fn media_list(v: &Value) -> anyhow::Result<Vec<MediaSummary>> {
    v.as_array().into_iter().flatten().map(to_summary).collect()
}

fn strings(v: &Value) -> Vec<String> {
    v.as_array()
        .into_iter()
        .flatten()
        .filter_map(|s| s.as_str().map(String::from))
        .collect()
}

pub fn to_details(v: &Value) -> anyhow::Result<MediaDetails> {
    if v.is_null() {
        anyhow::bail!("media not found");
    }
    let summary = to_summary(v)?;
    let relations = v["relations"]["edges"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|e| {
            matches!(
                e["relationType"].as_str(),
                Some(
                    "PREQUEL"
                        | "SEQUEL"
                        | "ADAPTATION"
                        | "SOURCE"
                        | "SIDE_STORY"
                        | "PARENT"
                        | "SPIN_OFF"
                        | "ALTERNATIVE"
                )
            )
        })
        .filter_map(|e| to_summary(&e["node"]).ok())
        .collect();
    let recommendations = v["recommendations"]["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|n| !n["mediaRecommendation"].is_null())
        .filter_map(|n| to_summary(&n["mediaRecommendation"]).ok())
        .collect();
    let list_entry = if v["mediaListEntry"].is_null() {
        None
    } else {
        let mut e = v["mediaListEntry"].clone();
        e["media"] = v.clone();
        to_entry(&e)?
    };
    Ok(MediaDetails {
        id_mal: v["idMal"].as_i64(),
        description: v["description"].as_str().map(clean_description),
        genres: strings(&v["genres"]),
        synonyms: strings(&v["synonyms"]),
        season: v["season"].as_str().map(String::from),
        duration: v["duration"].as_i64(),
        volumes: v["volumes"].as_i64(),
        next_airing_episode: v["nextAiringEpisode"]["episode"].as_i64(),
        studios: v["studios"]["nodes"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|n| n["name"].as_str().map(String::from))
            .collect(),
        relations,
        recommendations,
        list_entry,
        summary,
    })
}

pub fn to_entry(e: &Value) -> anyhow::Result<Option<LibraryEntry>> {
    let Some(status) = e["status"].as_str().and_then(ListStatus::parse) else {
        return Ok(None);
    };
    let score = e["score"].as_f64().filter(|s| *s > 0.0);
    Ok(Some(LibraryEntry {
        media: to_summary(&e["media"])?,
        status,
        progress: e["progress"].as_f64().unwrap_or(0.0),
        position: None,
        position_unit: None,
        score,
        synced: true,
        updated_at: e["updatedAt"].as_i64().unwrap_or(0),
    }))
}

/// AniList descriptions still carry `<br>` and `<i>` even with `asHtml: false`.
/// Strip all tags so nothing scraped is ever rendered as HTML.
fn clean_description(s: &str) -> String {
    let s = s
        .replace("<br>", "\n")
        .replace("<br/>", "\n")
        .replace("<br />", "\n");
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    let out = out
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#039;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">");
    let mut collapsed = String::new();
    for line in out.lines() {
        if line.trim().is_empty() && collapsed.ends_with("\n\n") {
            continue;
        }
        collapsed.push_str(line.trim_end());
        collapsed.push('\n');
    }
    collapsed.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn media() -> Value {
        json!({
            "id": 21, "idMal": 21, "type": "ANIME", "isAdult": false,
            "title": { "romaji": "One Piece", "english": null, "native": "ワンピース" },
            "coverImage": { "extraLarge": "https://x/xl.jpg", "large": "https://x/l.jpg", "color": "#e4a15d" },
            "bannerImage": null, "episodes": null, "chapters": null, "status": "RELEASING",
            "format": "TV", "averageScore": 88, "seasonYear": 1999, "startDate": { "year": 1999 }
        })
    }

    #[test]
    fn summary_from_json() {
        let s = to_summary(&media()).unwrap();
        assert_eq!(s.kind, MediaKind::Anime);
        assert_eq!(s.title.display(), "One Piece");
        assert_eq!(s.cover.as_deref(), Some("https://x/xl.jpg"));
    }

    #[test]
    fn details_with_entry() {
        let mut m = media();
        m["description"] = json!("Gol D. Roger<br><br>was <i>known</i> &amp; feared.");
        m["genres"] = json!(["Action"]);
        m["mediaListEntry"] =
            json!({ "status": "CURRENT", "progress": 1071, "score": 9.5, "updatedAt": 5 });
        let d = to_details(&m).unwrap();
        assert_eq!(
            d.description.as_deref(),
            Some("Gol D. Roger\n\nwas known & feared.")
        );
        let e = d.list_entry.unwrap();
        assert_eq!((e.status, e.progress), (ListStatus::Current, 1071.0));
    }
}

pub fn to_custom_lists(collection: &Value, kind: MediaKind) -> Vec<CustomList> {
    let key = if kind == MediaKind::Anime {
        "animeList"
    } else {
        "mangaList"
    };
    let mut out: Vec<CustomList> = collection["user"]["mediaListOptions"][key]["customLists"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(|name| CustomList {
            name: name.to_string(),
            kind,
            media_ids: vec![],
        })
        .collect();
    for list in collection["lists"].as_array().into_iter().flatten() {
        if list["isCustomList"].as_bool() != Some(true) {
            continue;
        }
        let Some(name) = list["name"].as_str() else {
            continue;
        };
        let ids = list["entries"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|e| e["mediaId"].as_i64());
        match out.iter_mut().find(|l| l.name == name) {
            Some(l) => l.media_ids.extend(ids),
            None => out.push(CustomList {
                name: name.to_string(),
                kind,
                media_ids: ids.collect(),
            }),
        }
    }
    out
}

#[cfg(test)]
mod custom_list_tests {
    use super::*;

    #[test]
    fn merges_names_with_entries() {
        let v = serde_json::json!({
            "lists": [
                { "name": "Watching", "isCustomList": false, "entries": [{ "mediaId": 1 }] },
                { "name": "Comfy", "isCustomList": true, "entries": [{ "mediaId": 1 }, { "mediaId": 7 }] }
            ],
            "user": { "mediaListOptions": { "animeList": { "customLists": ["Comfy", "Rewatch later"] }, "mangaList": { "customLists": ["Other"] } } }
        });
        let lists = to_custom_lists(&v, MediaKind::Anime);
        assert_eq!(
            lists
                .iter()
                .map(|l| (l.name.as_str(), l.media_ids.clone()))
                .collect::<Vec<_>>(),
            vec![("Comfy", vec![1, 7]), ("Rewatch later", vec![])]
        );
    }
}
