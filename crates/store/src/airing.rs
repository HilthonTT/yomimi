use sqlx::Row;
use yomimi_core::{AutoHistory, AutoRule};

use crate::{Store, now};

impl Store {
    pub async fn auto_rules(&self) -> anyhow::Result<Vec<AutoRule>> {
        let rows = sqlx::query("SELECT id, rule FROM auto_rules ORDER BY id")
            .fetch_all(&self.pool)
            .await?;
        Ok(rows
            .iter()
            .filter_map(|r| {
                let mut rule: AutoRule = serde_json::from_str(r.get::<&str, _>("rule")).ok()?;
                rule.id = r.get("id");
                Some(rule)
            })
            .collect())
    }

    pub async fn save_auto_rule(&self, rule: &AutoRule) -> anyhow::Result<i64> {
        let json = serde_json::to_string(rule)?;
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO auto_rules (media_id, rule) VALUES (?, ?)
             ON CONFLICT(media_id) DO UPDATE SET rule = excluded.rule
             RETURNING id",
        )
        .bind(rule.media_id)
        .bind(json)
        .fetch_one(&self.pool)
        .await?;
        Ok(id)
    }

    pub async fn delete_auto_rule(&self, id: i64) -> anyhow::Result<()> {
        sqlx::query("DELETE FROM auto_rules WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn auto_done(&self, media_id: i64, episode: f64) -> anyhow::Result<bool> {
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM auto_history WHERE media_id = ? AND episode = ? AND error IS NULL")
            .bind(media_id)
            .bind(episode)
            .fetch_one(&self.pool)
            .await?;
        Ok(n > 0)
    }

    /// When this episode's download last failed.
    pub async fn auto_failed_at(&self, media_id: i64, episode: f64) -> anyhow::Result<Option<i64>> {
        Ok(sqlx::query_scalar(
            "SELECT at FROM auto_history WHERE media_id = ? AND episode = ? AND error IS NOT NULL",
        )
        .bind(media_id)
        .bind(episode)
        .fetch_optional(&self.pool)
        .await?)
    }

    pub async fn record_auto(
        &self,
        media_id: i64,
        episode: f64,
        title: &str,
        error: Option<&str>,
    ) -> anyhow::Result<()> {
        sqlx::query(
            "INSERT INTO auto_history (media_id, episode, title, at, error) VALUES (?, ?, ?, ?, ?)
             ON CONFLICT(media_id, episode) DO UPDATE SET title = excluded.title, at = excluded.at, error = excluded.error",
        )
        .bind(media_id)
        .bind(episode)
        .bind(title)
        .bind(now())
        .bind(error)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn auto_history(&self, limit: i64) -> anyhow::Result<Vec<AutoHistory>> {
        let rows = sqlx::query(
            "SELECT media_id, episode, title, at, error FROM auto_history ORDER BY at DESC LIMIT ?",
        )
        .bind(limit)
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .iter()
            .map(|r| AutoHistory {
                media_id: r.get("media_id"),
                episode: r.get("episode"),
                title: r.get("title"),
                at: r.get("at"),
                error: r.get("error"),
            })
            .collect())
    }

    pub async fn last_auto_episode(&self, media_id: i64) -> anyhow::Result<Option<f64>> {
        Ok(sqlx::query_scalar(
            "SELECT MAX(episode) FROM auto_history WHERE media_id = ? AND error IS NULL",
        )
        .bind(media_id)
        .fetch_one(&self.pool)
        .await?)
    }

    pub async fn airing_seen(&self, media_id: i64) -> anyhow::Result<Option<i64>> {
        Ok(
            sqlx::query_scalar("SELECT episode FROM airing_seen WHERE media_id = ?")
                .bind(media_id)
                .fetch_optional(&self.pool)
                .await?,
        )
    }

    /// When yomimi first saw that this episode was out.
    pub async fn airing_seen_at(&self, media_id: i64, episode: i64) -> anyhow::Result<Option<i64>> {
        let at: Option<Option<i64>> = sqlx::query_scalar(
            "SELECT seen_at FROM airing_seen WHERE media_id = ? AND episode = ?",
        )
        .bind(media_id)
        .bind(episode)
        .fetch_optional(&self.pool)
        .await?;
        Ok(at.flatten())
    }

    pub async fn set_airing_seen(&self, media_id: i64, episode: i64) -> anyhow::Result<()> {
        sqlx::query("INSERT INTO airing_seen (media_id, episode, seen_at) VALUES (?, ?, ?) ON CONFLICT(media_id) DO UPDATE SET episode = excluded.episode, seen_at = excluded.seen_at")
            .bind(media_id)
            .bind(episode)
            .bind(now())
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}
