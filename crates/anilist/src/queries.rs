const MEDIA_FIELDS: &str = "
  id idMal type isAdult
  title { romaji english native }
  coverImage { extraLarge large color }
  bannerImage episodes chapters status format averageScore seasonYear
  startDate { year }
";

fn with_fields(q: &str) -> String {
    q.replace("{FIELDS}", MEDIA_FIELDS)
}

pub static SEARCH: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
    with_fields(
        "query ($q: String, $type: MediaType, $adult: Boolean, $page: Int, $perPage: Int) {
          Page(page: $page, perPage: $perPage) {
            media(search: $q, type: $type, sort: SEARCH_MATCH, isAdult: $adult) { {FIELDS} }
          }
        }",
    )
});

pub static BROWSE: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
    with_fields(
        "query ($type: MediaType, $sort: [MediaSort], $page: Int, $perPage: Int, $season: MediaSeason, $year: Int) {
          Page(page: $page, perPage: $perPage) {
            media(type: $type, sort: $sort, season: $season, seasonYear: $year, isAdult: false) { {FIELDS} }
          }
        }"
    )
});

pub static DETAILS: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
    with_fields(
        "query ($id: Int) {
          Media(id: $id) {
            {FIELDS}
            description(asHtml: false) genres synonyms season duration volumes
            nextAiringEpisode { episode }
            studios(isMain: true) { nodes { name } }
            relations { edges { relationType node { {FIELDS} } } }
            recommendations(perPage: 12, sort: RATING_DESC) { nodes { mediaRecommendation { {FIELDS} } } }
            mediaListEntry { status progress score(format: POINT_10_DECIMAL) updatedAt }
          }
        }"
    )
});

pub const VIEWER: &str = "query { Viewer { id name avatar { large } } }";

pub static USER_LIST: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
    with_fields(
        "query ($user: Int, $type: MediaType) {
          MediaListCollection(userId: $user, type: $type) {
            lists { entries { status progress score(format: POINT_10_DECIMAL) updatedAt media { {FIELDS} } } }
          }
        }"
    )
});

pub const CUSTOM_LISTS: &str = "query ($user: Int, $type: MediaType) {
  MediaListCollection(userId: $user, type: $type) {
    lists { name isCustomList entries { mediaId } }
    user { mediaListOptions { animeList { customLists } mangaList { customLists } } }
  }
}";

pub const SET_CUSTOM_LISTS: &str = "mutation ($id: Int, $lists: [String]) {
  SaveMediaListEntry(mediaId: $id, customLists: $lists) { id }
}";

pub const SAVE_ENTRY: &str =
    "mutation ($id: Int, $status: MediaListStatus, $progress: Int, $scoreRaw: Int) {
  SaveMediaListEntry(mediaId: $id, status: $status, progress: $progress, scoreRaw: $scoreRaw) { id }
}";

pub const ENTRY_ID: &str = "query ($id: Int) { Media(id: $id) { mediaListEntry { id } } }";

pub const DELETE_ENTRY: &str = "mutation ($id: Int) { DeleteMediaListEntry(id: $id) { deleted } }";

pub static ENTRIES: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
    with_fields(
        "query ($user: Int, $ids: [Int]) {
          Page(perPage: 50) {
            mediaList(userId: $user, mediaId_in: $ids) {
              status progress score(format: POINT_10_DECIMAL) updatedAt media { {FIELDS} }
            }
          }
        }",
    )
});

pub static SCHEDULE: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
    with_fields(
        "query ($from: Int, $to: Int, $page: Int) {
          Page(page: $page, perPage: 50) {
            pageInfo { hasNextPage }
            airingSchedules(airingAt_greater: $from, airingAt_lesser: $to, sort: TIME) {
              episode airingAt media { {FIELDS} }
            }
          }
        }",
    )
});

pub static AIRING: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
    with_fields(
        "query ($ids: [Int], $page: Int) {
          Page(page: $page, perPage: 50) {
            pageInfo { hasNextPage }
            media(id_in: $ids, type: ANIME) { {FIELDS} nextAiringEpisode { episode airingAt } }
          }
        }",
    )
});

pub const MAL_IDS: &str = "query ($ids: [Int]) {
  Page(perPage: 50) { media(id_in: $ids) { id idMal } }
}";

pub static BY_MAL_IDS: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
    with_fields(
        "query ($ids: [Int], $type: MediaType) {
          Page(perPage: 50) { media(idMal_in: $ids, type: $type) { {FIELDS} } }
        }",
    )
});
