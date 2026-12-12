mod bytes;
pub mod entries;
pub mod journals;
pub mod notebooks;
pub mod sizes;
pub mod tags;

pub use bytes::{b64, b64_clearable, b64_nullable, b64_opt};

use errors::AppError;

pub const MAX_NAME_LEN: usize = 255;
pub const PASSPHRASE_HINT_MAX: usize = 255;
pub const JOURNAL_THEMES: &[&str] = &[
    "",
    "silk",
    "cupcake",
    "bumblebee",
    "emerald",
    "corporate",
    "nord",
    "lemonade",
    "winter",
    "caramellatte",
    "retro",
    "dim",
    "forest",
    "dracula",
    "night",
    "coffee",
    "synthwave",
    "abyss",
    "luxury",
    "halloween",
    "sunset",
];
pub const MAX_ICON_LEN: usize = 128;
pub const KEY_SALT_MAX: usize = 1024;
pub const ENCRYPTED_DEK_MAX: usize = 8192;
pub const NOTEBOOK_NAME_MAX: usize = 256;
pub const ENTRY_TITLE_MAX: usize = 1024;
pub const ENTRY_CONTENT_MAX: usize = 5 * 1024 * 1024;
pub const TAG_LABEL_MAX: usize = 256;
pub const TAG_LABEL_HASH_LEN: usize = 32;
pub const ENTRY_TAGS_MAX: usize = 50;
pub const TAG_FILTER_MAX: usize = 20;

pub(crate) fn require_bytes(value: &[u8], field: &str) -> Result<(), AppError> {
    if value.is_empty() {
        return Err(AppError::BadRequest(format!("{field} is required")));
    }
    Ok(())
}

pub(crate) fn require_bytes_max(value: &[u8], field: &str, max: usize) -> Result<(), AppError> {
    require_bytes(value, field)?;
    if value.len() > max {
        return Err(AppError::BadRequest(format!("{field} is too long")));
    }
    Ok(())
}

pub(crate) fn map_db(err: sqlx::Error) -> AppError {
    if let sqlx::Error::Database(db_err) = &err
        && let Some(code) = db_err.code()
    {
        match code.as_ref() {
            "23505" => return AppError::Conflict,
            "23514" => return AppError::BadRequest(check_violation_message(db_err.message())),
            "23503" => return AppError::NotFound,
            _ => {}
        }
    }
    AppError::from(err)
}

fn check_violation_message(message: &str) -> String {
    if message.contains("journals_passphrase_hint") {
        "passphrase hint is too long".into()
    } else if message.contains("journals_theme") {
        "invalid theme".into()
    } else if message.contains("notebooks_name_len") {
        "notebook name is too long".into()
    } else if message.contains("notebooks_template_entry_content_len") {
        "notebook template is too large".into()
    } else if message.contains("entries_title_len") {
        "entry title is too long".into()
    } else if message.contains("entries_content_len") {
        "entry content is too large".into()
    } else if message.contains("tags_label_hash_len") {
        "label_hash must be 32 bytes".into()
    } else if message.contains("tags_label_len") {
        "tag label is too long".into()
    } else if message.contains("violates check constraint") {
        "invalid request".into()
    } else {
        message.to_string()
    }
}
