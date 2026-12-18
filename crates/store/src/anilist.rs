//! What the library knows about the AniList account it syncs with.

use yomimi_core::{LibraryEntry, MediaKind};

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
        sqlx::query("DELETE FROM library WHERE media_id = ?").bind(media_id).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Titles whose entry has to be deleted from this AniList account.
    pub async fn pending_deletes(&self, user: i64) -> anyhow::Result<Vec<i64>> {
        Ok(sqlx::query_scalar("SELECT media_id FROM pending_deletes WHERE user_id IN (?, 0)")
            .bind(user)
            .fetch_all(&self.pool)
            .await?)
    }

    pub async fn pending_delete_count(&self) -> anyhow::Result<i64> {
        Ok(sqlx::query_scalar("SELECT COUNT(*) FROM pending_deletes").fetch_one(&self.pool).await?)
    }

    pub async fn is_pending_delete(&self, media_id: i64) -> anyhow::Result<bool> {
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM pending_deletes WHERE media_id = ?")
            .bind(media_id)
            .fetch_one(&self.pool)
            .await?;
        Ok(n > 0)
    }

    pub async fn finish_delete(&self, media_id: i64) -> anyhow::Result<()> {
        sqlx::query("DELETE FROM pending_deletes WHERE media_id = ?").bind(media_id).execute(&self.pool).await?;
        Ok(())
    }

    /// Drops removals made before the account was known, so the next login can't apply them to another one.
    pub async fn forget_unknown_deletes(&self) -> anyhow::Result<()> {
        sqlx::query("DELETE FROM pending_deletes WHERE user_id = 0").execute(&self.pool).await?;
        Ok(())
    }

    /// Updates local rows from the account's list. Rows with unsynced changes and titles waiting
    /// to be removed are left alone. Returns how many rows changed.
    pub async fn import_remote(&self, entries: &[LibraryEntry], user: i64) -> anyhow::Result<usize> {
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

    /// Synced titles that were on this account before but aren't in `entries`.
    pub async fn missing_remote(&self, kind: MediaKind, entries: &[LibraryEntry], user: i64) -> anyhow::Result<Vec<i64>> {
        let present: std::collections::HashSet<i64> = entries.iter().map(|e| e.media.id).collect();
        let known: Vec<i64> = sqlx::query_scalar(
            "SELECT l.media_id FROM library l JOIN media m ON m.id = l.media_id
             WHERE l.synced = 1 AND l.anilist_user = ? AND m.kind = ?",
        )
        .bind(user)
        .bind(kind.as_str())
        .fetch_all(&self.pool)
        .await?;
        Ok(known.into_iter().filter(|id| !present.contains(id)).collect())
    }

    /// Removes titles deleted on AniList, unless they changed here in the meantime.
    pub async fn prune_remote(&self, ids: &[i64], user: i64) -> anyhow::Result<usize> {
        let mut n = 0;
        for id in ids {
            let res = sqlx::query("DELETE FROM library WHERE media_id = ? AND synced = 1 AND anilist_user = ?")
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
