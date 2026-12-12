use chrono::NaiveDate;
use errors::AppError;
use journal::entries::{ListOrder, ListParams, ListSort};
use sqlx::PgPool;
use user::GoogleAccount;
use uuid::Uuid;

fn account() -> GoogleAccount {
    GoogleAccount {
        google_account_id: "g-journal".into(),
        name: "Journalist".into(),
        email: Some("journal@example.com".into()),
        email_verified: true,
        avatar_url: None,
    }
}

fn params(sort: ListSort) -> ListParams {
    ListParams {
        sort,
        order: ListOrder::Desc,
        cursor: None,
        cursor_date: None,
        limit: 50,
    }
}

fn date(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).expect("date")
}

#[sqlx::test(migrations = "../db/migrations")]
async fn entries_sorted_by_entry_date(pool: PgPool) {
    let user = user::login_with_google(&pool, &account())
        .await
        .expect("user");
    let created = journal::journals::create(&pool, user.id, "Notes", b"salt", b"dek", None, None)
        .await
        .expect("journal");
    let notebook = journal::notebooks::create(&pool, user.id, created.id, b"notebook", None)
        .await
        .expect("notebook");

    let mut ids = Vec::new();
    for day in [
        date(2026, 3, 1),
        date(2026, 1, 1),
        date(2026, 3, 1),
        date(2026, 2, 1),
    ] {
        let entry = journal::entries::create(&pool, user.id, notebook.id, b"t", b"c", Some(day))
            .await
            .expect("entry");
        ids.push(entry.id);
    }
    let (tie_low, tie_high) = (ids[0].min(ids[2]), ids[0].max(ids[2]));
    let expected_asc = vec![ids[1], ids[3], tie_low, tie_high];

    let walk = async |order: ListOrder| {
        let mut seen = Vec::new();
        let mut cursor = None;
        let mut cursor_date = None;
        loop {
            let page = journal::entries::list(
                &pool,
                user.id,
                notebook.id,
                ListParams {
                    sort: ListSort::EntryDate,
                    order,
                    cursor,
                    cursor_date,
                    limit: 1,
                },
            )
            .await
            .expect("list");
            seen.extend(page.entries.iter().map(|entry| entry.id));
            if page.next_cursor.is_none() {
                assert!(page.next_cursor_date.is_none());
                break;
            }
            assert!(page.next_cursor_date.is_some());
            cursor = page.next_cursor;
            cursor_date = page.next_cursor_date;
        }
        seen
    };

    assert_eq!(walk(ListOrder::Asc).await, expected_asc);
    let expected_desc: Vec<Uuid> = expected_asc.iter().rev().copied().collect();
    assert_eq!(walk(ListOrder::Desc).await, expected_desc);

    let missing = journal::entries::list(
        &pool,
        user.id,
        notebook.id,
        ListParams {
            cursor: Some(ids[0]),
            ..params(ListSort::EntryDate)
        },
    )
    .await
    .expect_err("missing cursor_date");
    match missing {
        AppError::BadRequest(message) => {
            assert_eq!(message, "cursor_date is required with sort=entry_date")
        }
        other => panic!("expected bad request, got {other:?}"),
    }
}

#[sqlx::test(migrations = "../db/migrations")]
async fn journal_crud(pool: PgPool) {
    let user = user::login_with_google(&pool, &account())
        .await
        .expect("user");

    let created = journal::journals::create(
        &pool,
        user.id,
        "Notes",
        b"salt",
        b"dek-bytes",
        Some("hint"),
        None,
    )
    .await
    .expect("journal");
    assert_eq!(created.name, "Notes");
    assert_eq!(created.passphrase_hint.as_deref(), Some("hint"));
    assert!(!created.mask);
    assert_eq!(created.theme, "");

    let themed = journal::journals::update(
        &pool,
        user.id,
        created.id,
        None,
        None,
        None,
        None,
        None,
        Some("forest"),
    )
    .await
    .expect("theme");
    assert_eq!(themed.theme, "forest");

    let invalid = journal::journals::update(
        &pool,
        user.id,
        created.id,
        None,
        None,
        None,
        None,
        None,
        Some("neon"),
    )
    .await
    .expect_err("invalid theme");
    match invalid {
        AppError::BadRequest(message) => assert_eq!(message, "invalid theme"),
        other => panic!("expected bad request, got {other:?}"),
    }

    let cleared = journal::journals::update(
        &pool,
        user.id,
        created.id,
        None,
        None,
        None,
        None,
        None,
        Some(""),
    )
    .await
    .expect("clear theme");
    assert_eq!(cleared.theme, "");

    let notebook =
        journal::notebooks::create(&pool, user.id, created.id, b"notebook-name", Some("book"))
            .await
            .expect("notebook");
    assert_eq!(notebook.name, b"notebook-name");

    let entry = journal::entries::create(&pool, user.id, notebook.id, b"title", b"body", None)
        .await
        .expect("entry");
    assert_eq!(entry.title, b"title");
    assert_eq!(entry.content, b"body");
    assert_eq!(entry.total_size, (b"title".len() + b"body".len()) as i64);
    assert_eq!(entry.entry_date, entry.created_at.date_naive());

    let page = journal::entries::list(&pool, user.id, notebook.id, params(ListSort::Created))
        .await
        .expect("list");
    assert_eq!(page.entries.len(), 1);
    assert!(page.next_cursor.is_none());
    assert!(page.next_cursor_date.is_none());

    let fetched = journal::entries::get(&pool, user.id, entry.id)
        .await
        .expect("get");
    assert_eq!(fetched.content, b"body");

    journal::entries::update(&pool, user.id, entry.id, Some(b"new-title"), None, None)
        .await
        .expect("update");
    let updated = journal::entries::get(&pool, user.id, entry.id)
        .await
        .expect("get updated");
    assert_eq!(updated.title, b"new-title");
    assert_eq!(
        updated.total_size,
        (b"new-title".len() + b"body".len()) as i64
    );
    assert!(updated.updated_at.is_some());

    let dated = chrono::NaiveDate::from_ymd_opt(2020, 1, 15).expect("date");
    journal::entries::update(&pool, user.id, entry.id, None, None, Some(dated))
        .await
        .expect("update date");
    let dated_entry = journal::entries::get(&pool, user.id, entry.id)
        .await
        .expect("get dated");
    assert_eq!(dated_entry.entry_date, dated);
    assert_eq!(dated_entry.title, b"new-title");
}
