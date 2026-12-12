use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, patch, put};
use axum::{Json, Router};
use db::AppState;
use errors::AppError;
use journal::tags::{self, Tag};
use serde::Deserialize;
use utils::UserId;
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/journals/{journal_id}/tags", get(list).post(create))
        .route("/tags/{id}", patch(update).delete(delete))
        .route("/entries/{id}/tags", put(set_entry_tags))
}

#[derive(Deserialize)]
struct TagBody {
    #[serde(with = "journal::b64")]
    label: Vec<u8>,
    #[serde(with = "journal::b64")]
    label_hash: Vec<u8>,
}

#[derive(Deserialize)]
struct EntryTagsBody {
    tag_ids: Vec<Uuid>,
}

async fn list(
    State(state): State<AppState>,
    UserId(user_id): UserId,
    Path(journal_id): Path<Uuid>,
) -> Result<Json<Vec<Tag>>, AppError> {
    Ok(Json(tags::list(&state.db, user_id, journal_id).await?))
}

async fn create(
    State(state): State<AppState>,
    UserId(user_id): UserId,
    Path(journal_id): Path<Uuid>,
    Json(body): Json<TagBody>,
) -> Result<(StatusCode, Json<Tag>), AppError> {
    let (tag, created) = tags::create(
        &state.db,
        user_id,
        journal_id,
        &body.label,
        &body.label_hash,
    )
    .await?;
    if !created {
        return Ok((StatusCode::OK, Json(tag)));
    }
    tracing::info!(
        tag_id = %tag.id,
        journal_id = %journal_id,
        user_id = %user_id,
        "tag created"
    );
    Ok((StatusCode::CREATED, Json(tag)))
}

async fn update(
    State(state): State<AppState>,
    UserId(user_id): UserId,
    Path(id): Path<Uuid>,
    Json(body): Json<TagBody>,
) -> Result<Json<Tag>, AppError> {
    Ok(Json(
        tags::update(&state.db, user_id, id, &body.label, &body.label_hash).await?,
    ))
}

async fn delete(
    State(state): State<AppState>,
    UserId(user_id): UserId,
    Path(id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    tags::delete(&state.db, user_id, id).await?;
    tracing::info!(tag_id = %id, user_id = %user_id, "tag deleted");
    Ok(StatusCode::NO_CONTENT)
}

async fn set_entry_tags(
    State(state): State<AppState>,
    UserId(user_id): UserId,
    Path(id): Path<Uuid>,
    Json(body): Json<EntryTagsBody>,
) -> Result<StatusCode, AppError> {
    tags::set_entry_tags(&state.db, user_id, id, &body.tag_ids).await?;
    Ok(StatusCode::NO_CONTENT)
}
