use chrono::{DateTime, NaiveDate, Utc};
use errors::AppError;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use utils::generate_uuid;
use uuid::Uuid;

use crate::{ENTRY_CONTENT_MAX, ENTRY_TITLE_MAX, TAG_FILTER_MAX, map_db, require_bytes_max};

pub const ENTRY_LIST_DEFAULT_LIMIT: i64 = 50;
pub const ENTRY_LIST_MAX_LIMIT: i64 = 100;

#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ListOrder {
    #[default]
    Desc,
    Asc,
}

#[derive(Debug, Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ListSort {
    #[default]
    Created,
    EntryDate,
}

#[derive(Debug, Clone)]
pub struct ListParams {
    pub sort: ListSort,
    pub order: ListOrder,
    pub cursor: Option<Uuid>,
    pub cursor_date: Option<NaiveDate>,
    /// Entries must have every one of these tags. Empty means no filter.
    pub tag_ids: Vec<Uuid>,
    pub limit: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct EntryPage {
    pub entries: Vec<EntrySummary>,
    pub next_cursor: Option<Uuid>,
    pub next_cursor_date: Option<NaiveDate>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct Entry {
    pub id: Uuid,
    pub notebook_id: Uuid,
    #[serde(with = "crate::b64")]
    pub title: Vec<u8>,
    #[serde(with = "crate::b64")]
    pub content: Vec<u8>,
    pub total_size: i64,
    pub entry_date: NaiveDate,
    pub tag_ids: Vec<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, sqlx::FromRow)]
pub struct EntrySummary {
    pub id: Uuid,
    pub notebook_id: Uuid,
    #[serde(with = "crate::b64")]
    pub title: Vec<u8>,
    pub total_size: i64,
    pub entry_date: NaiveDate,
    pub tag_ids: Vec<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: Option<DateTime<Utc>>,
}

pub fn validate_title(title: &[u8]) -> Result<(), AppError> {
    require_bytes_max(title, "title", ENTRY_TITLE_MAX)
}

pub fn validate_content(content: &[u8]) -> Result<(), AppError> {
    if content.len() > ENTRY_CONTENT_MAX {
        return Err(AppError::BadRequest("content is too large".into()));
    }
    Ok(())
}

pub fn list_limit(limit: Option<i64>) -> Result<i64, AppError> {
    match limit {
        None => Ok(ENTRY_LIST_DEFAULT_LIMIT),
        Some(n) if (1..=ENTRY_LIST_MAX_LIMIT).contains(&n) => Ok(n),
        Some(_) => Err(AppError::BadRequest(
            "limit must be between 1 and 100".into(),
        )),
    }
}

pub async fn list(
    pool: &PgPool,
    user_id: Uuid,
    notebook_id: Uuid,
    params: ListParams,
) -> Result<EntryPage, AppError> {
    crate::notebooks::get(pool, user_id, notebook_id).await?;
    let ListParams {
        sort,
        order,
        cursor,
        cursor_date,
        mut tag_ids,
        limit,
    } = params;
    tag_ids.sort();
    tag_ids.dedup();
    if tag_ids.len() > TAG_FILTER_MAX {
        return Err(AppError::BadRequest("too many tags in filter".into()));
    }
    let fetch = limit + 1;
    let mut entries = match (sort, order, cursor, cursor_date) {
        (ListSort::Created, ListOrder::Desc, None, _) => sqlx::query_as!(
            EntrySummary,
            r#"
                SELECT e.id, e.notebook_id, e.title, e.total_size, e.entry_date,
                    ARRAY(
                        SELECT et.tag_id FROM entry_tags et WHERE et.entry_id = e.id ORDER BY et.tag_id
                    ) AS "tag_ids!",
                    e.created_at, e.updated_at
                FROM entries e
                WHERE e.notebook_id = $1
                    AND $2::uuid[] <@ ARRAY(SELECT et.tag_id FROM entry_tags et WHERE et.entry_id = e.id)
                ORDER BY e.id DESC
                LIMIT $3
            "#,
            notebook_id,
            &tag_ids,
            fetch,
        )
        .fetch_all(pool)
        .await
        .map_err(map_db)?,
        (ListSort::Created, ListOrder::Desc, Some(cursor), _) => sqlx::query_as!(
            EntrySummary,
            r#"
                SELECT e.id, e.notebook_id, e.title, e.total_size, e.entry_date,
                    ARRAY(
                        SELECT et.tag_id FROM entry_tags et WHERE et.entry_id = e.id ORDER BY et.tag_id
                    ) AS "tag_ids!",
                    e.created_at, e.updated_at
                FROM entries e
                WHERE e.notebook_id = $1
                    AND $2::uuid[] <@ ARRAY(SELECT et.tag_id FROM entry_tags et WHERE et.entry_id = e.id)
                    AND e.id < $3
                ORDER BY e.id DESC
                LIMIT $4
            "#,
            notebook_id,
            &tag_ids,
            cursor,
            fetch,
        )
        .fetch_all(pool)
        .await
        .map_err(map_db)?,
        (ListSort::Created, ListOrder::Asc, None, _) => sqlx::query_as!(
            EntrySummary,
            r#"
                SELECT e.id, e.notebook_id, e.title, e.total_size, e.entry_date,
                    ARRAY(
                        SELECT et.tag_id FROM entry_tags et WHERE et.entry_id = e.id ORDER BY et.tag_id
                    ) AS "tag_ids!",
                    e.created_at, e.updated_at
                FROM entries e
                WHERE e.notebook_id = $1
                    AND $2::uuid[] <@ ARRAY(SELECT et.tag_id FROM entry_tags et WHERE et.entry_id = e.id)
                ORDER BY e.id ASC
                LIMIT $3
            "#,
            notebook_id,
            &tag_ids,
            fetch,
        )
        .fetch_all(pool)
        .await
        .map_err(map_db)?,
        (ListSort::Created, ListOrder::Asc, Some(cursor), _) => sqlx::query_as!(
            EntrySummary,
            r#"
                SELECT e.id, e.notebook_id, e.title, e.total_size, e.entry_date,
                    ARRAY(
                        SELECT et.tag_id FROM entry_tags et WHERE et.entry_id = e.id ORDER BY et.tag_id
                    ) AS "tag_ids!",
                    e.created_at, e.updated_at
                FROM entries e
                WHERE e.notebook_id = $1
                    AND $2::uuid[] <@ ARRAY(SELECT et.tag_id FROM entry_tags et WHERE et.entry_id = e.id)
                    AND e.id > $3
                ORDER BY e.id ASC
                LIMIT $4
            "#,
            notebook_id,
            &tag_ids,
            cursor,
            fetch,
        )
        .fetch_all(pool)
        .await
        .map_err(map_db)?,
        (ListSort::EntryDate, _, Some(_), None) => {
            return Err(AppError::BadRequest(
                "cursor_date is required with sort=entry_date".into(),
            ));
        }
        (ListSort::EntryDate, ListOrder::Desc, None, _) => sqlx::query_as!(
            EntrySummary,
            r#"
                SELECT e.id, e.notebook_id, e.title, e.total_size, e.entry_date,
                    ARRAY(
                        SELECT et.tag_id FROM entry_tags et WHERE et.entry_id = e.id ORDER BY et.tag_id
                    ) AS "tag_ids!",
                    e.created_at, e.updated_at
                FROM entries e
                WHERE e.notebook_id = $1
                    AND $2::uuid[] <@ ARRAY(SELECT et.tag_id FROM entry_tags et WHERE et.entry_id = e.id)
                ORDER BY e.entry_date DESC, e.id DESC
                LIMIT $3
            "#,
            notebook_id,
            &tag_ids,
            fetch,
        )
        .fetch_all(pool)
        .await
        .map_err(map_db)?,
        (ListSort::EntryDate, ListOrder::Desc, Some(cursor), Some(cursor_date)) => sqlx::query_as!(
            EntrySummary,
            r#"
                SELECT e.id, e.notebook_id, e.title, e.total_size, e.entry_date,
                    ARRAY(
                        SELECT et.tag_id FROM entry_tags et WHERE et.entry_id = e.id ORDER BY et.tag_id
                    ) AS "tag_ids!",
                    e.created_at, e.updated_at
                FROM entries e
                WHERE e.notebook_id = $1
                    AND $2::uuid[] <@ ARRAY(SELECT et.tag_id FROM entry_tags et WHERE et.entry_id = e.id)
                    AND (e.entry_date, e.id) < ($3, $4)
                ORDER BY e.entry_date DESC, e.id DESC
                LIMIT $5
            "#,
            notebook_id,
            &tag_ids,
            cursor_date,
            cursor,
            fetch,
        )
        .fetch_all(pool)
        .await
        .map_err(map_db)?,
        (ListSort::EntryDate, ListOrder::Asc, None, _) => sqlx::query_as!(
            EntrySummary,
            r#"
                SELECT e.id, e.notebook_id, e.title, e.total_size, e.entry_date,
                    ARRAY(
                        SELECT et.tag_id FROM entry_tags et WHERE et.entry_id = e.id ORDER BY et.tag_id
                    ) AS "tag_ids!",
                    e.created_at, e.updated_at
                FROM entries e
                WHERE e.notebook_id = $1
                    AND $2::uuid[] <@ ARRAY(SELECT et.tag_id FROM entry_tags et WHERE et.entry_id = e.id)
                ORDER BY e.entry_date ASC, e.id ASC
                LIMIT $3
            "#,
            notebook_id,
            &tag_ids,
            fetch,
        )
        .fetch_all(pool)
        .await
        .map_err(map_db)?,
        (ListSort::EntryDate, ListOrder::Asc, Some(cursor), Some(cursor_date)) => sqlx::query_as!(
            EntrySummary,
            r#"
                SELECT e.id, e.notebook_id, e.title, e.total_size, e.entry_date,
                    ARRAY(
                        SELECT et.tag_id FROM entry_tags et WHERE et.entry_id = e.id ORDER BY et.tag_id
                    ) AS "tag_ids!",
                    e.created_at, e.updated_at
                FROM entries e
                WHERE e.notebook_id = $1
                    AND $2::uuid[] <@ ARRAY(SELECT et.tag_id FROM entry_tags et WHERE et.entry_id = e.id)
                    AND (e.entry_date, e.id) > ($3, $4)
                ORDER BY e.entry_date ASC, e.id ASC
                LIMIT $5
            "#,
            notebook_id,
            &tag_ids,
            cursor_date,
            cursor,
            fetch,
        )
        .fetch_all(pool)
        .await
        .map_err(map_db)?,
    };
    let last = if (entries.len() as i64) > limit {
        entries.truncate(limit as usize);
        entries.last()
    } else {
        None
    };
    let next_cursor = last.map(|entry| entry.id);
    let next_cursor_date = match sort {
        ListSort::Created => None,
        ListSort::EntryDate => last.map(|entry| entry.entry_date),
    };
    Ok(EntryPage {
        entries,
        next_cursor,
        next_cursor_date,
    })
}

pub async fn get(pool: &PgPool, user_id: Uuid, id: Uuid) -> Result<Entry, AppError> {
    sqlx::query_as!(
        Entry,
        r#"
            SELECT e.id, e.notebook_id, e.title, e.content, e.total_size, e.entry_date,
                ARRAY(
                    SELECT et.tag_id FROM entry_tags et WHERE et.entry_id = e.id ORDER BY et.tag_id
                ) AS "tag_ids!",
                e.created_at, e.updated_at
            FROM entries e
            JOIN notebooks s ON s.id = e.notebook_id
            JOIN journals w ON w.id = s.journal_id
            WHERE e.id = $1 AND w.user_id = $2
        "#,
        id,
        user_id,
    )
    .fetch_optional(pool)
    .await
    .map_err(map_db)?
    .ok_or(AppError::NotFound)
}

pub async fn create(
    pool: &PgPool,
    user_id: Uuid,
    notebook_id: Uuid,
    title: &[u8],
    content: &[u8],
    entry_date: Option<NaiveDate>,
    tag_ids: &[Uuid],
) -> Result<Entry, AppError> {
    validate_title(title)?;
    validate_content(content)?;
    let tag_ids = crate::tags::normalize_tag_ids(tag_ids)?;

    let mut tx = pool.begin().await.map_err(map_db)?;
    let mut entry = sqlx::query_as!(
        Entry,
        r#"
            INSERT INTO entries (id, notebook_id, title, content, entry_date)
            SELECT $1, $2, $3, $4, COALESCE($5, CURRENT_DATE)
            FROM notebooks s
            JOIN journals w ON w.id = s.journal_id
            WHERE s.id = $2 AND w.user_id = $6
            RETURNING id, notebook_id, title, content, total_size, entry_date,
                '{}'::uuid[] AS "tag_ids!", created_at, updated_at
        "#,
        generate_uuid(),
        notebook_id,
        title,
        content,
        entry_date,
        user_id,
    )
    .fetch_optional(&mut *tx)
    .await
    .map_err(map_db)?
    .ok_or(AppError::NotFound)?;
    crate::tags::link_entry_tags(&mut tx, entry.id, &tag_ids).await?;
    tx.commit().await.map_err(map_db)?;
    entry.tag_ids = tag_ids;
    Ok(entry)
}

pub async fn update(
    pool: &PgPool,
    user_id: Uuid,
    id: Uuid,
    title: Option<&[u8]>,
    content: Option<&[u8]>,
    entry_date: Option<NaiveDate>,
) -> Result<(), AppError> {
    if title.is_none() && content.is_none() && entry_date.is_none() {
        return Err(AppError::BadRequest("no fields to update".into()));
    }
    if let Some(title) = title {
        validate_title(title)?;
    }
    if let Some(content) = content {
        validate_content(content)?;
    }

    let result = sqlx::query!(
        r#"
            UPDATE entries e
            SET title = COALESCE($3, e.title),
                content = COALESCE($4, e.content),
                entry_date = COALESCE($5, e.entry_date)
            FROM notebooks s, journals w
            WHERE e.id = $1
                AND e.notebook_id = s.id
                AND s.journal_id = w.id
                AND w.user_id = $2
        "#,
        id,
        user_id,
        title,
        content,
        entry_date,
    )
    .execute(pool)
    .await
    .map_err(map_db)?;
    if result.rows_affected() == 0 {
        return Err(AppError::NotFound);
    }
    Ok(())
}

pub async fn delete(pool: &PgPool, user_id: Uuid, id: Uuid) -> Result<(), AppError> {
    let result = sqlx::query!(
        r#"
            DELETE FROM entries e
            USING notebooks s, journals w
            WHERE e.id = $1
                AND e.notebook_id = s.id
                AND s.journal_id = w.id
                AND w.user_id = $2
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
