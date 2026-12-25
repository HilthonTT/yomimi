//! What the library knows about the AniList account it syncs with.

use yomimi_core::{LibraryEntry, ListStatus, MediaKind};

use crate::Store;

impl Store {
    /// Removes a title. With `account` set, its AniList entry is deleted on the next push;
    /// 0 stands for an account that isn't known yet.
    pub async fn remove_entry(&self, media_id: i64, account: Option<i64>) -> anyhow::Result<()> {
        let mut tx = self.pool.begin().await?;
        if let Some(user) = account {
            sqlx::query(
                "INSERT INTO pending_deletes (media_id, user_id) VALUES (?, ?)
                 ON CONFLICT(media_id) DO UPDATE SET user_id = excluded.user_id",
            )
            .bind(media_id)
            .bind(user)
            .execute(&mut *tx)
            .await?;
        }
        sqlx::query("DELETE FROM library WHERE media_id = ?")
            .bind(media_id)
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Titles whose entry has to be deleted from this AniList account.
    pub async fn pending_deletes(&self, user: i64) -> anyhow::Result<Vec<i64>> {
        Ok(
            sqlx::query_scalar("SELECT media_id FROM pending_deletes WHERE user_id IN (?, 0)")
                .bind(user)
                .fetch_all(&self.pool)
                .await?,
        )
    }

    pub async fn pending_delete_count(&self) -> anyhow::Result<i64> {
        Ok(sqlx::query_scalar("SELECT COUNT(*) FROM pending_deletes")
            .fetch_one(&self.pool)
            .await?)
    }

    pub async fn is_pending_delete(&self, media_id: i64) -> anyhow::Result<bool> {
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM pending_deletes WHERE media_id = ?")
            .bind(media_id)
            .fetch_one(&self.pool)
            .await?;
        Ok(n > 0)
    }

    pub async fn finish_delete(&self, media_id: i64) -> anyhow::Result<()> {
        sqlx::query("DELETE FROM pending_deletes WHERE media_id = ?")
            .bind(media_id)
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Drops removals made before the account was known, so the next login can't apply them to another one.
    pub async fn forget_unknown_deletes(&self) -> anyhow::Result<()> {
        sqlx::query("DELETE FROM pending_deletes WHERE user_id = 0")
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Updates local rows from the account's list. Rows with unsynced changes and titles waiting
    /// to be removed are left alone. Returns how many rows changed.
    pub async fn import_remote(
        &self,
        entries: &[LibraryEntry],
        user: i64,
    ) -> anyhow::Result<usize> {
        let mut tx = self.pool.begin().await?;
        let mut n = 0;
        for e in entries {
            Self::upsert_media_on(&mut tx, &e.media).await?;
            // AniList only stores whole numbers: 10.5 comes back as 10, which isn't a change.
            let res = sqlx::query(
                "INSERT INTO library (media_id, status, progress, score, synced, updated_at, anilist_user)
                 SELECT ?1, ?2, ?3, ?4, 1, ?5, ?6
                 WHERE NOT EXISTS (SELECT 1 FROM pending_deletes WHERE media_id = ?1)
                 ON CONFLICT(media_id) DO UPDATE SET status = ?2, score = ?4, anilist_user = ?6,
                   progress = CASE WHEN CAST(library.progress AS INTEGER) = CAST(?3 AS INTEGER) THEN library.progress ELSE ?3 END,
                   position_s = CASE WHEN CAST(library.progress AS INTEGER) = CAST(?3 AS INTEGER) THEN library.position_s END,
                   updated_at = MAX(library.updated_at, ?5)
                 WHERE library.synced = 1
                   AND (library.status <> ?2 OR library.score IS NOT ?4 OR library.anilist_user IS NOT ?6
                        OR CAST(library.progress AS INTEGER) <> CAST(?3 AS INTEGER))",
            )
            .bind(e.media.id)
            .bind(e.status.as_str())
            .bind(e.progress)
            .bind(e.score)
            .bind(e.updated_at)
            .bind(user)
            .execute(&mut *tx)
            .await?;
            n += res.rows_affected() as usize;
        }
        tx.commit().await?;
        Ok(n)
    }

    /// Changed titles that were never compared with this account. It may be further along.
    pub async fn uncompared(&self, user: i64) -> anyhow::Result<Vec<i64>> {
        Ok(sqlx::query_scalar(
            "SELECT media_id FROM library WHERE synced = 0 AND anilist_user IS NOT ?",
        )
        .bind(user)
        .fetch_all(&self.pool)
        .await?)
    }

    /// Has every waiting change compared with the account again. Call when someone logs in: the
    /// list may have moved on since.
    pub async fn compare_again(&self) -> anyhow::Result<()> {
        sqlx::query("UPDATE library SET anilist_user = NULL WHERE synced = 0")
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    /// Settles `ids` against what the account has of them. Whichever is further along wins, or the
    /// newer one when they're equal. Titles that stay ahead here are ready to send.
    pub async fn merge_remote(
        &self,
        ids: &[i64],
        found: &[LibraryEntry],
        user: i64,
    ) -> anyhow::Result<()> {
        for id in ids {
            let Some(local) = self.entry(*id).await?.filter(|e| !e.synced) else {
                continue;
            };
            let there = found.iter().find(|e| e.media.id == *id).filter(|r| {
                let (here, there) = (local.progress.floor(), r.progress.floor());
                // Started again here after finishing it, so being behind is right.
                let again = local.status == ListStatus::Repeating
                    && r.status == ListStatus::Completed
                    && local.updated_at > r.updated_at;
                if again {
                    return false;
                }
                there > here || (there == here && r.updated_at >= local.updated_at)
            });
            let merged = match there {
                None => local.clone(),
                Some(r) => LibraryEntry {
                    status: r.status,
                    progress: if r.progress.floor() == local.progress.floor() {
                        local.progress
                    } else {
                        r.progress
                    },
                    score: r.score.or(local.score),
                    // Only a score AniList doesn't have is left to send.
                    synced: r.score.is_some() || local.score.is_none(),
                    updated_at: local.updated_at.max(r.updated_at),
                    ..local.clone()
                },
            };
            // Skipped when it changed in the meantime. The next sync compares it again.
            sqlx::query(
                "UPDATE library SET anilist_user = ?1, status = ?2, progress = ?3, score = ?4, synced = ?5, updated_at = ?6,
                   position_s = CASE WHEN position_unit > ?3 THEN position_s END
                 WHERE media_id = ?7 AND synced = 0 AND updated_at = ?8",
            )
            .bind(user)
            .bind(merged.status.as_str())
            .bind(merged.progress)
            .bind(merged.score)
            .bind(merged.synced as i64)
            .bind(merged.updated_at)
            .bind(id)
            .bind(local.updated_at)
            .execute(&self.pool)
            .await?;
        }
        Ok(())
    }

    /// Synced titles that were on this account before but aren't in `entries`.
    pub async fn missing_remote(
        &self,
        kind: MediaKind,
        entries: &[LibraryEntry],
        user: i64,
    ) -> anyhow::Result<Vec<i64>> {
        let present: std::collections::HashSet<i64> = entries.iter().map(|e| e.media.id).collect();
        let known: Vec<i64> = sqlx::query_scalar(
            "SELECT l.media_id FROM library l JOIN media m ON m.id = l.media_id
             WHERE l.synced = 1 AND l.anilist_user = ? AND m.kind = ?",
        )
        .bind(user)
        .bind(kind.as_str())
        .fetch_all(&self.pool)
        .await?;
        Ok(known
            .into_iter()
            .filter(|id| !present.contains(id))
            .collect())
    }

    /// Removes titles deleted on AniList, unless they changed here in the meantime.
    pub async fn prune_remote(&self, ids: &[i64], user: i64) -> anyhow::Result<usize> {
        let mut n = 0;
        for id in ids {
            let res = sqlx::query(
                "DELETE FROM library WHERE media_id = ? AND synced = 1 AND anilist_user = ?",
            )
            .bind(id)
            .bind(user)
            .execute(&self.pool)
            .await?;
            n += res.rows_affected() as usize;
        }
        Ok(n)
    }

    /// Marks a row synced unless it changed again after `seen_at`.
    pub async fn mark_synced(&self, media_id: i64, seen_at: i64, user: i64) -> anyhow::Result<()> {
        sqlx::query("UPDATE library SET synced = 1, anilist_user = ? WHERE media_id = ? AND updated_at <= ?")
            .bind(user)
            .bind(media_id)
            .bind(seen_at)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}
