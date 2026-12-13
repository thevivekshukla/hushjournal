use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Json, Router};
use chrono::NaiveDate;
use db::AppState;
use errors::AppError;
use journal::entries::{
    self, BookmarkListParams, Entry, EntryPage, ListOrder, ListParams, ListSort,
};
use serde::Deserialize;
use utils::UserId;
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/notebooks/{notebook_id}/entries", get(list).post(create))
        .route("/journals/{journal_id}/bookmarks", get(list_bookmarks))
        .route("/entries/{id}", get(get_one).patch(update).delete(delete))
}

#[derive(Deserialize)]
struct CreateEntry {
    #[serde(with = "journal::b64")]
    title: Vec<u8>,
    #[serde(with = "journal::b64")]
    content: Vec<u8>,
    #[serde(default)]
    entry_date: Option<NaiveDate>,
    #[serde(default)]
    bookmarked: Option<bool>,
    #[serde(default)]
    tag_ids: Vec<Uuid>,
}

#[derive(Deserialize)]
struct ListQuery {
    cursor: Option<Uuid>,
    cursor_date: Option<NaiveDate>,
    #[serde(default)]
    sort: ListSort,
    #[serde(default)]
    order: ListOrder,
    /// Comma-separated tag ids; entries must have all of them.
    tags: Option<String>,
    #[serde(default)]
    bookmarked: bool,
    limit: Option<i64>,
}

#[derive(Deserialize)]
struct BookmarkQuery {
    cursor: Option<Uuid>,
    cursor_date: Option<NaiveDate>,
    #[serde(default)]
    sort: ListSort,
    #[serde(default)]
    order: ListOrder,
    limit: Option<i64>,
}

fn parse_tag_ids(value: Option<&str>) -> Result<Vec<Uuid>, AppError> {
    value
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(|id| Uuid::parse_str(id).map_err(|_| AppError::BadRequest("invalid tag id".into())))
        .collect()
}

#[derive(Deserialize)]
struct UpdateEntry {
    #[serde(default, deserialize_with = "journal::b64_opt::deserialize")]
    title: Option<Vec<u8>>,
    #[serde(default, deserialize_with = "journal::b64_opt::deserialize")]
    content: Option<Vec<u8>>,
    #[serde(default)]
    entry_date: Option<NaiveDate>,
    #[serde(default)]
    bookmarked: Option<bool>,
}

async fn list(
    State(state): State<AppState>,
    UserId(user_id): UserId,
    Path(notebook_id): Path<Uuid>,
    Query(query): Query<ListQuery>,
) -> Result<Json<EntryPage>, AppError> {
    let params = ListParams {
        sort: query.sort,
        order: query.order,
        cursor: query.cursor,
        cursor_date: query.cursor_date,
        tag_ids: parse_tag_ids(query.tags.as_deref())?,
        bookmarked: query.bookmarked,
        limit: entries::list_limit(query.limit)?,
    };
    Ok(Json(
        entries::list(&state.db, user_id, notebook_id, params).await?,
    ))
}

async fn list_bookmarks(
    State(state): State<AppState>,
    UserId(user_id): UserId,
    Path(journal_id): Path<Uuid>,
    Query(query): Query<BookmarkQuery>,
) -> Result<Json<EntryPage>, AppError> {
    let params = BookmarkListParams {
        sort: query.sort,
        order: query.order,
        cursor: query.cursor,
        cursor_date: query.cursor_date,
        limit: entries::list_limit(query.limit)?,
    };
    Ok(Json(
        entries::list_journal_bookmarks(&state.db, user_id, journal_id, params).await?,
    ))
}

async fn get_one(
    State(state): State<AppState>,
    UserId(user_id): UserId,
    Path(id): Path<Uuid>,
) -> Result<Json<Entry>, AppError> {
    Ok(Json(entries::get(&state.db, user_id, id).await?))
}

async fn create(
    State(state): State<AppState>,
    UserId(user_id): UserId,
    Path(notebook_id): Path<Uuid>,
    Json(body): Json<CreateEntry>,
) -> Result<(StatusCode, Json<Entry>), AppError> {
    let entry = entries::create(
        &state.db,
        user_id,
        notebook_id,
        &body.title,
        &body.content,
        body.entry_date,
        body.bookmarked,
        &body.tag_ids,
    )
    .await?;
    tracing::info!(
        entry_id = %entry.id,
        notebook_id = %notebook_id,
        user_id = %user_id,
        "entry created"
    );
    Ok((StatusCode::CREATED, Json(entry)))
}

async fn update(
    State(state): State<AppState>,
    UserId(user_id): UserId,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateEntry>,
) -> Result<StatusCode, AppError> {
    entries::update(
        &state.db,
        user_id,
        id,
        body.title.as_deref(),
        body.content.as_deref(),
        body.entry_date,
        body.bookmarked,
    )
    .await?;
    Ok(StatusCode::NO_CONTENT)
}

async fn delete(
    State(state): State<AppState>,
    UserId(user_id): UserId,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    entries::delete(&state.db, user_id, id).await?;
    tracing::info!(entry_id = %id, user_id = %user_id, "entry deleted");
    Ok(StatusCode::NO_CONTENT)
}
