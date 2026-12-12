use chrono::{DateTime, Utc};
use errors::AppError;
use serde::Serialize;
use sqlx::{PgConnection, PgPool};
use utils::generate_uuid;
use uuid::Uuid;

use crate::{ENTRY_TAGS_MAX, TAG_LABEL_HASH_LEN, TAG_LABEL_MAX, map_db, require_bytes_max};

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Tag {
    pub id: Uuid,
    pub journal_id: Uuid,
    #[serde(with = "crate::b64")]
    pub label: Vec<u8>,
    #[serde(with = "crate::b64")]
    pub label_hash: Vec<u8>,
    pub created_at: DateTime<Utc>,
    pub updated_at: Option<DateTime<Utc>>,
}

fn validate(label: &[u8], label_hash: &[u8]) -> Result<(), AppError> {
    require_bytes_max(label, "label", TAG_LABEL_MAX)?;
    if label_hash.len() != TAG_LABEL_HASH_LEN {
        return Err(AppError::BadRequest("label_hash must be 32 bytes".into()));
    }
    Ok(())
}

/// Sorted and deduplicated, matching the `ORDER BY tag_id` used when entries return `tag_ids`.
pub fn normalize_tag_ids(tag_ids: &[Uuid]) -> Result<Vec<Uuid>, AppError> {
    let mut tag_ids = tag_ids.to_vec();
    tag_ids.sort();
    tag_ids.dedup();
    if tag_ids.len() > ENTRY_TAGS_MAX {
        return Err(AppError::BadRequest("too many tags".into()));
    }
    Ok(tag_ids)
}

pub async fn list(pool: &PgPool, user_id: Uuid, journal_id: Uuid) -> Result<Vec<Tag>, AppError> {
    crate::journals::get(pool, user_id, journal_id).await?;
    sqlx::query_as!(
        Tag,
        r#"
            SELECT id, journal_id, label, label_hash, created_at, updated_at
            FROM tags
            WHERE journal_id = $1
            ORDER BY id
        "#,
        journal_id,
    )
    .fetch_all(pool)
    .await
    .map_err(map_db)
}

/// Returns the existing tag (and `false`) when the journal already has one with `label_hash`.
pub async fn create(
    pool: &PgPool,
    user_id: Uuid,
    journal_id: Uuid,
    label: &[u8],
    label_hash: &[u8],
) -> Result<(Tag, bool), AppError> {
    validate(label, label_hash)?;
    crate::journals::get(pool, user_id, journal_id).await?;

    let created = sqlx::query_as!(
        Tag,
        r#"
            INSERT INTO tags (id, journal_id, label, label_hash)
            VALUES ($1, $2, $3, $4)
            ON CONFLICT (journal_id, label_hash) DO NOTHING
            RETURNING id, journal_id, label, label_hash, created_at, updated_at
        "#,
        generate_uuid(),
        journal_id,
        label,
        label_hash,
    )
    .fetch_optional(pool)
    .await
    .map_err(map_db)?;
    if let Some(tag) = created {
        return Ok((tag, true));
    }

    let existing = sqlx::query_as!(
        Tag,
        r#"
            SELECT id, journal_id, label, label_hash, created_at, updated_at
            FROM tags
            WHERE journal_id = $1 AND label_hash = $2
        "#,
        journal_id,
        label_hash,
    )
    .fetch_optional(pool)
    .await
    .map_err(map_db)?
    .ok_or(AppError::NotFound)?;
    Ok((existing, false))
}

pub async fn update(
    pool: &PgPool,
    user_id: Uuid,
    id: Uuid,
    label: &[u8],
    label_hash: &[u8],
) -> Result<Tag, AppError> {
    validate(label, label_hash)?;
    sqlx::query_as!(
        Tag,
        r#"
            UPDATE tags t
            SET label = $3, label_hash = $4
            FROM journals w
            WHERE t.id = $1 AND t.journal_id = w.id AND w.user_id = $2
            RETURNING t.id, t.journal_id, t.label, t.label_hash, t.created_at, t.updated_at
        "#,
        id,
        user_id,
        label,
        label_hash,
    )
    .fetch_optional(pool)
    .await
    .map_err(map_db)?
    .ok_or(AppError::NotFound)
}

pub async fn delete(pool: &PgPool, user_id: Uuid, id: Uuid) -> Result<(), AppError> {
    let result = sqlx::query!(
        r#"
            DELETE FROM tags t
            USING journals w
            WHERE t.id = $1 AND t.journal_id = w.id AND w.user_id = $2
        "#,
        id,
        user_id,
    )
    .execute(pool)
    .await
    .map_err(map_db)?;
    if result.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    Ok(())
}

/// Replaces the entry's tags. Returns the stored set (sorted, deduplicated).
pub async fn set_entry_tags(
    pool: &PgPool,
    user_id: Uuid,
    entry_id: Uuid,
    tag_ids: &[Uuid],
) -> Result<Vec<Uuid>, AppError> {
    let tag_ids = normalize_tag_ids(tag_ids)?;
    let mut tx = pool.begin().await.map_err(map_db)?;
    sqlx::query_scalar!(
        r#"
            SELECT e.id
            FROM entries e
            JOIN notebooks s ON s.id = e.notebook_id
            JOIN journals w ON w.id = s.journal_id
            WHERE e.id = $1 AND w.user_id = $2
            FOR UPDATE OF e
        "#,
        entry_id,
        user_id,
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(map_db)?
    .ok_or(AppError::NotFound)?;
    sqlx::query!("DELETE FROM entry_tags WHERE entry_id = $1", entry_id)
        .execute(&mut *tx)
        .await
        .map_err(map_db)?;
    link_entry_tags(&mut tx, entry_id, &tag_ids).await?;
    tx.commit().await.map_err(map_db)?;
    Ok(tag_ids)
}

/// Links normalized `tag_ids` to an entry that has no links yet. Every tag must belong to the
/// entry's journal.
pub(crate) async fn link_entry_tags(
    conn: &mut PgConnection,
    entry_id: Uuid,
    tag_ids: &[Uuid],
) -> Result<(), AppError> {
    if tag_ids.is_empty() {
        return Ok(());
    }
    let inserted = sqlx::query!(
        r#"
            INSERT INTO entry_tags (entry_id, tag_id)
            SELECT e.id, t.id
            FROM entries e
            JOIN notebooks s ON s.id = e.notebook_id
            JOIN tags t ON t.journal_id = s.journal_id
            WHERE e.id = $1 AND t.id = ANY($2)
        "#,
        entry_id,
        tag_ids,
    )
    .execute(&mut *conn)
    .await
    .map_err(map_db)?
    .rows_affected();
    if inserted != tag_ids.len() as u64 {
        return Err(AppError::BadRequest("unknown tag".into()));
    }
    Ok(())
}
