use std::cmp::Reverse;
use std::time::Duration;

use leptos::prelude::*;
use yomimi_core::{LibraryEntry, ListStatus, MediaKind};

use crate::app::{Auth, LibraryVersion};
use crate::components::card::EntryGrid;
use crate::components::icons::Icon;
use crate::components::ui::{Empty, ErrorBox, INPUT, PageHeader, SELECT, SkeletonGrid, Tabs};
use crate::i18n::{status_key, t, tf};
use crate::ipc;
use crate::nav::Nav;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sort {
    Updated,
    Title,
    Score,
    Year,
}

impl Sort {
    const ALL: [(Self, &'static str, &'static str); 4] = [
        (Self::Updated, "updated", "library.sort_updated"),
        (Self::Title, "title", "library.sort_title"),
        (Self::Score, "score", "library.sort_score"),
        (Self::Year, "year", "library.sort_year"),
    ];

    fn parse(id: &str) -> Self {
        Self::ALL
            .iter()
            .find(|(_, i, _)| *i == id)
            .map_or(Self::Updated, |(s, ..)| *s)
    }
}

/// Keeps the titles that contain every word of `query` in any language, then sorts them.
/// `entries` come most recently updated first, which also decides ties.
fn arrange(mut entries: Vec<LibraryEntry>, query: &str, sort: Sort) -> Vec<LibraryEntry> {
    let query = query.to_lowercase();
    let words: Vec<&str> = query.split_whitespace().collect();
    if !words.is_empty() {
        entries.retain(|e| {
            let t = &e.media.title;
            let names = [&t.english, &t.romaji, &t.native]
                .into_iter()
                .flatten()
                .map(|n| n.to_lowercase())
                .collect::<Vec<_>>()
                .join("\n");
            words.iter().all(|w| names.contains(w))
        });
    }
    match sort {
        Sort::Updated => {}
        Sort::Title => entries.sort_by_cached_key(|e| e.media.title.display().to_lowercase()),
        // Titles without a score go last.
        Sort::Score => {
            entries.sort_by(|a, b| b.score.unwrap_or(0.0).total_cmp(&a.score.unwrap_or(0.0)))
        }
        Sort::Year => entries.sort_by_key(|e| Reverse(e.media.year)),
    }
    entries
}

/// What the Library page shows. Lives as long as the app, so going back finds it as it was.
#[derive(Clone, Copy)]
pub struct LibraryFilters {
    kind: RwSignal<Option<MediaKind>>,
    status: RwSignal<Option<ListStatus>>,
    custom: RwSignal<Option<String>>,
    /// The text in the search box, and the text the list is filtered by once typing pauses.
    query: RwSignal<String>,
    search: RwSignal<String>,
    sort: RwSignal<Sort>,
}

impl LibraryFilters {
    pub fn new() -> Self {
        Self {
            kind: RwSignal::new(None),
            status: RwSignal::new(None),
            custom: RwSignal::new(None),
            query: RwSignal::new(String::new()),
            search: RwSignal::new(String::new()),
            sort: RwSignal::new(Sort::Updated),
        }
    }

    /// Clears the filters. The sort order stays until the app closes.
    fn reset(&self) {
        self.kind.set(None);
        self.status.set(None);
        self.custom.set(None);
        self.query.set(String::new());
        self.search.set(String::new());
    }
}

#[component]
pub fn Library() -> impl IntoView {
    let version = expect_context::<LibraryVersion>().0;
    let filters = expect_context::<LibraryFilters>();
    if !expect_context::<Nav>().returning("/library") {
        filters.reset();
    }
    let LibraryFilters {
        kind,
        status,
        custom,
        query,
        search,
        sort,
    } = filters;
    let data = LocalResource::new(move || {
        version.track();
        ipc::get_library(kind.get())
    });
    // These come from AniList, so they're only asked for once per visit and account.
    let auth = expect_context::<Auth>().0;
    let account =
        Memo::new(move |_| auth.with(|a| a.as_ref().and_then(|a| a.viewer.as_ref()).map(|v| v.id)));
    let lists = LocalResource::new(move || {
        account.track();
        ipc::custom_lists(None)
    });

    let kinds = vec![
        (None, t("library.all").to_string()),
        (Some(MediaKind::Anime), t("nav.anime").to_string()),
        (Some(MediaKind::Manga), t("nav.manga").to_string()),
    ];

    view! {
        <div class="pb-12">
            <PageHeader title=t("nav.library")>
                <Tabs options=kinds value=kind/>
                <leptos_router::components::A href="/stats" attr:class=crate::components::ui::BTN_GHOST>
                    <crate::components::icons::Icon name="chart" class="h-4 w-4"/>{t("stats.title")}
                </leptos_router::components::A>
            </PageHeader>
            <div class="mb-4 flex flex-wrap items-center gap-3 px-10">
                <div class="relative w-72">
                    <Icon name="search" class="pointer-events-none absolute top-1/2 left-3 h-4 w-4 -translate-y-1/2 text-faint"/>
                    <input
                        class=format!("{INPUT} pl-9")
                        placeholder=t("library.search")
                        aria-label=t("library.search")
                        prop:value=move || query.get()
                        on:input=move |e| {
                            let v = event_target_value(&e);
                            query.set(v.clone());
                            set_timeout(move || if query.get_untracked() == v { search.set(v) }, Duration::from_millis(150));
                        }
                    />
                </div>
                <select class=SELECT aria-label=t("library.sort") title=t("library.sort") on:change=move |e| sort.set(Sort::parse(&event_target_value(&e)))>
                    {Sort::ALL.into_iter().map(|(s, id, label)| view! {
                        <option value=id selected=move || sort.get() == s>{t(label)}</option>
                    }).collect_view()}
                </select>
            </div>
            <div class="px-10">
                {move || match data.get() {
                    None => view! { <SkeletonGrid/> }.into_any(),
                    Some(Err(e)) => view! { <ErrorBox message=tf("library.load_failed", &[&e]) retry=Callback::new(move |_| data.refetch())/> }.into_any(),
                    Some(Ok(all)) if all.is_empty() => view! { <Empty message=t("library.empty")/> }.into_any(),
                    Some(Ok(all)) => {
                        let counts: Vec<(ListStatus, usize)> = ListStatus::ALL
                            .iter()
                            .map(|s| (*s, all.iter().filter(|e| e.status == *s).count()))
                            .filter(|(_, n)| *n > 0)
                            .collect();
                        let total = all.len();
                        if status.get_untracked().is_some_and(|s| !counts.iter().any(|(c, _)| *c == s)) {
                            status.set(None);
                        }
                        let mut named: Vec<(String, Vec<i64>)> = Vec::new();
                        let loaded = lists.get().and_then(|r| r.ok());
                        let lists_known = loaded.is_some();
                        for l in loaded.unwrap_or_default().into_iter().filter(|l| kind.get().is_none_or(|k| k == l.kind)) {
                            match named.iter_mut().find(|(n, _)| *n == l.name) {
                                Some((_, ids)) => ids.extend(l.media_ids),
                                None => named.push((l.name, l.media_ids)),
                            }
                        }
                        if lists_known && custom.get_untracked().is_some_and(|c| !named.iter().any(|(n, _)| *n == c)) {
                            custom.set(None);
                        }
                        let in_list = custom.get().and_then(|c| named.iter().find(|(n, _)| *n == c).map(|(_, ids)| ids.clone()));
                        let shown: Vec<_> = all
                            .into_iter()
                            .filter(|e| status.get().is_none_or(|s| s == e.status))
                            .filter(|e| in_list.as_ref().is_none_or(|ids| ids.contains(&e.media.id)))
                            .collect();
                        let searched = search.get();
                        let shown = arrange(shown, &searched, sort.get());
                        view! {
                            <div class="mb-6 flex flex-wrap gap-2">
                                <Chip label=format!("{} · {total}", t("library.all")) active=Signal::derive(move || status.get().is_none()) on_click=Callback::new(move |_| status.set(None))/>
                                {counts.into_iter().map(|(s, n)| view! {
                                    <Chip label=format!("{} · {n}", t(status_key(s))) active=Signal::derive(move || status.get() == Some(s)) on_click=Callback::new(move |_| status.set(Some(s)))/>
                                }).collect_view()}
                            </div>
                            {(!named.is_empty()).then(|| view! {
                                <div class="-mt-3 mb-6 flex flex-wrap items-center gap-2">
                                    <span class="mr-1 text-xs font-medium uppercase tracking-wider text-faint">{t("library.custom_lists")}</span>
                                    {named.into_iter().map(|(name, ids)| {
                                        let key = name.clone();
                                        let pick = name.clone();
                                        view! {
                                            <Chip label=format!("{name} · {}", ids.len()) active=Signal::derive(move || custom.get().as_deref() == Some(key.as_str())) on_click=Callback::new(move |_| custom.update(|c| *c = if c.as_deref() == Some(pick.as_str()) { None } else { Some(pick.clone()) }))/>
                                        }
                                    }).collect_view()}
                                </div>
                            })}
                            {if shown.is_empty() {
                                let message = match searched.trim() {
                                    "" => t("library.nothing_here").to_string(),
                                    q => tf("library.no_match", &[q]),
                                };
                                view! { <Empty message=message/> }.into_any()
                            } else {
                                view! { <EntryGrid items=shown/> }.into_any()
                            }}
                        }
                        .into_any()
                    }
                }}
            </div>
        </div>
    }
}

#[component]
fn Chip(label: String, active: Signal<bool>, on_click: Callback<()>) -> impl IntoView {
    view! {
        <button
            class=move || if active.get() {
                "rounded-pill bg-accent-bg px-3.5 py-1.5 text-sm text-accent-fg"
            } else {
                "rounded-pill bg-surface px-3.5 py-1.5 text-sm text-muted transition-colors duration-150 hover:bg-raised hover:text-text"
            }
            on:click=move |_| on_click.run(())
        >{label}</button>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use yomimi_core::{MediaSummary, Title};

    fn entry(
        id: i64,
        english: Option<&str>,
        romaji: &str,
        score: Option<f64>,
        year: Option<i64>,
    ) -> LibraryEntry {
        LibraryEntry {
            media: MediaSummary {
                id,
                kind: MediaKind::Anime,
                title: Title {
                    romaji: Some(romaji.into()),
                    english: english.map(Into::into),
                    native: None,
                },
                cover: None,
                banner: None,
                color: None,
                episodes: None,
                chapters: None,
                status: None,
                format: None,
                score: None,
                year,
            },
            status: ListStatus::Current,
            progress: 0.0,
            position: None,
            position_unit: None,
            score,
            synced: true,
            updated_at: -id,
        }
    }

    fn ids(query: &str, sort: Sort) -> Vec<i64> {
        let all = vec![
            entry(
                1,
                Some("Frieren: Beyond Journey's End"),
                "Sousou no Frieren",
                None,
                Some(2023),
            ),
            entry(2, None, "bocchi the rock!", Some(8.0), Some(2022)),
            entry(
                3,
                Some("Attack on Titan"),
                "Shingeki no Kyojin",
                Some(9.5),
                None,
            ),
            entry(
                4,
                Some("Cowboy Bebop"),
                "Cowboy Bebop",
                Some(8.0),
                Some(1998),
            ),
        ];
        arrange(all, query, sort)
            .iter()
            .map(|e| e.media.id)
            .collect()
    }

    #[test]
    fn searches_every_title_language() {
        assert_eq!(ids("  ", Sort::Updated), [1, 2, 3, 4]);
        assert_eq!(ids("KYOJIN", Sort::Updated), [3]);
        assert_eq!(ids("end frieren", Sort::Updated), [1]);
        assert!(ids("frieren bebop", Sort::Updated).is_empty());
    }

    #[test]
    fn sorts_with_missing_values_last() {
        assert_eq!(ids("", Sort::Title), [3, 2, 4, 1]);
        assert_eq!(ids("", Sort::Score), [3, 2, 4, 1]);
        assert_eq!(ids("", Sort::Year), [1, 2, 4, 3]);
    }
}
