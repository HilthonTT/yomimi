use crate::Store;
use sqlx::AssertSqlSafe;

/// The list services that are sent changes, each with its own record of what was sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListService {
    MyAnimeList,
    Kitsu,
    Simkl,
    MangaUpdates,
    Shikimori,
}

impl ListService {
    fn table(self) -> &'static str {
        match self {
            Self::MyAnimeList => "mal_sync",
            Self::Kitsu => "kitsu_sync",
            Self::Simkl => "simkl_sync",
            Self::MangaUpdates => "mangaupdates_sync",
            Self::Shikimori => "shikimori_sync",
        }
    }
}

impl Store {
    /// Call when someone logs in, before the login is saved. A new account counts as having the
    /// whole library, so only later changes are sent. The account from last time still gets the
    /// changes that were waiting.
    pub async fn account_connected(&self, service: ListService, user: &str) -> anyhow::Result<()> {
        let key = format!("{}_account", service.table());
        let same = match self.get_value(&key).await? {
            Some(last) => last == user,
            // Logged in before accounts were remembered: most likely the same one.
            None => {
                let sql = format!("SELECT EXISTS (SELECT 1 FROM {})", service.table());
                sqlx::query_scalar::<_, bool>(AssertSqlSafe(sql))
                    .fetch_one(&self.pool)
                    .await?
            }
        };
        if !same {
            match service {
                ListService::MyAnimeList => {
                    self.mal_reset().await?;
                    self.mal_mark_all_pushed().await?;
                }
                ListService::Kitsu => {
                    self.kitsu_reset().await?;
                    self.kitsu_mark_all_pushed().await?;
                }
                ListService::Simkl => {
                    self.simkl_reset().await?;
                    self.simkl_mark_all_pushed().await?;
                }
                ListService::MangaUpdates => {
                    self.mangaupdates_reset().await?;
                    self.mangaupdates_mark_all_pushed().await?;
                }
                ListService::Shikimori => {
                    self.shikimori_reset().await?;
                    self.shikimori_mark_all_pushed().await?;
                }
            }
        }
        self.set_value(&key, user).await
    }
}
