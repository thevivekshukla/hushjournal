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
        tag_ids: Vec::new(),
        bookmarked: false,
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
        let entry =
            journal::entries::create(&pool, user.id, notebook.id, b"t", b"c", Some(day), None, &[])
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
                    tag_ids: Vec::new(),
                    bookmarked: false,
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

    let entry = journal::entries::create(&pool, user.id, notebook.id, b"title", b"body", None, None, &[])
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

    journal::entries::update(&pool, user.id, entry.id, Some(b"new-title"), None, None, None)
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
    journal::entries::update(&pool, user.id, entry.id, None, None, Some(dated), None)
        .await
        .expect("update date");
    let dated_entry = journal::entries::get(&pool, user.id, entry.id)
        .await
        .expect("get dated");
    assert_eq!(dated_entry.entry_date, dated);
    assert_eq!(dated_entry.title, b"new-title");
}

fn bad_request(err: AppError) -> String {
    match err {
        AppError::BadRequest(message) => message,
        other => panic!("expected bad request, got {other:?}"),
    }
}

#[sqlx::test(migrations = "../db/migrations")]
async fn tags_match_by_hash_and_filter_entries(pool: PgPool) {
    use journal::{entries, tags};

    let user = user::login_with_google(&pool, &account())
        .await
        .expect("user");
    let home_journal = journal::journals::create(&pool, user.id, "A", b"salt", b"dek", None, None)
        .await
        .expect("journal a");
    let other_journal = journal::journals::create(&pool, user.id, "B", b"salt", b"dek", None, None)
        .await
        .expect("journal b");
    let notebook = journal::notebooks::create(&pool, user.id, home_journal.id, b"nb", None)
        .await
        .expect("notebook");

    let (work, created) = tags::create(&pool, user.id, home_journal.id, b"work-1", &[1; 32])
        .await
        .expect("work");
    assert!(created);
    let (again, created) = tags::create(&pool, user.id, home_journal.id, b"work-2", &[1; 32])
        .await
        .expect("work again");
    assert!(!created);
    assert_eq!(again.id, work.id);
    assert_eq!(again.label, b"work-1");
    let (home, _) = tags::create(&pool, user.id, home_journal.id, b"home", &[2; 32])
        .await
        .expect("home");
    let (foreign, created) = tags::create(&pool, user.id, other_journal.id, b"work", &[1; 32])
        .await
        .expect("foreign");
    assert!(created);
    assert_ne!(foreign.id, work.id);

    let short = tags::create(&pool, user.id, home_journal.id, b"x", &[3; 31])
        .await
        .expect_err("short hash");
    assert_eq!(bad_request(short), "label_hash must be 32 bytes");

    let clash = tags::update(&pool, user.id, home.id, b"home", &[1; 32])
        .await
        .expect_err("rename clash");
    assert!(matches!(clash, AppError::Conflict), "got {clash:?}");
    let renamed = tags::update(&pool, user.id, home.id, b"house", &[3; 32])
        .await
        .expect("rename");
    assert_eq!(renamed.label, b"house");

    let both = {
        let mut ids = vec![work.id, home.id];
        ids.sort();
        ids
    };
    let tagged = entries::create(
        &pool,
        user.id,
        notebook.id,
        b"t",
        b"c",
        None,
        None,
        &[home.id, work.id, work.id],
    )
    .await
    .expect("tagged entry");
    assert_eq!(tagged.tag_ids, both);

    let work_only = entries::create(&pool, user.id, notebook.id, b"t", b"c", None, None, &[])
        .await
        .expect("work entry");
    let stored = tags::set_entry_tags(&pool, user.id, work_only.id, &[work.id])
        .await
        .expect("set tags");
    assert_eq!(stored, vec![work.id]);

    let untagged = entries::create(&pool, user.id, notebook.id, b"t", b"c", None, None, &[])
        .await
        .expect("untagged entry");

    let cross = entries::create(&pool, user.id, notebook.id, b"t", b"c", None, None, &[foreign.id])
        .await
        .expect_err("foreign tag on create");
    assert_eq!(bad_request(cross), "unknown tag");
    let cross = tags::set_entry_tags(&pool, user.id, untagged.id, &[work.id, foreign.id])
        .await
        .expect_err("foreign tag on set");
    assert_eq!(bad_request(cross), "unknown tag");
    let untouched = entries::get(&pool, user.id, untagged.id)
        .await
        .expect("untagged");
    assert!(untouched.tag_ids.is_empty());

    let filtered = async |tag_ids: Vec<Uuid>, limit: i64| {
        let mut seen = Vec::new();
        let mut cursor = None;
        loop {
            let page = entries::list(
                &pool,
                user.id,
                notebook.id,
                ListParams {
                    cursor,
                    tag_ids: tag_ids.clone(),
                    limit,
                    ..params(ListSort::Created)
                },
            )
            .await
            .expect("list");
            seen.extend(page.entries.iter().map(|entry| entry.id));
            if page.next_cursor.is_none() {
                break;
            }
            cursor = page.next_cursor;
        }
        seen
    };

    assert_eq!(
        filtered(Vec::new(), 50).await,
        vec![untagged.id, work_only.id, tagged.id]
    );
    assert_eq!(
        filtered(vec![work.id], 1).await,
        vec![work_only.id, tagged.id]
    );
    assert_eq!(filtered(vec![work.id, home.id], 1).await, vec![tagged.id]);
    assert!(filtered(vec![foreign.id], 50).await.is_empty());

    tags::delete(&pool, user.id, home.id)
        .await
        .expect("delete tag");
    let after = entries::get(&pool, user.id, tagged.id)
        .await
        .expect("tagged");
    assert_eq!(after.tag_ids, vec![work.id]);
    let remaining = tags::list(&pool, user.id, home_journal.id)
        .await
        .expect("tags");
    assert_eq!(
        remaining.iter().map(|tag| tag.id).collect::<Vec<_>>(),
        vec![work.id]
    );
}

#[sqlx::test(migrations = "../db/migrations")]
async fn bookmarks_filter_notebook_and_journal(pool: PgPool) {
    use journal::entries::{self, BookmarkListParams};

    let user = user::login_with_google(&pool, &account())
        .await
        .expect("user");
    let home_journal = journal::journals::create(&pool, user.id, "A", b"salt", b"dek", None, None)
        .await
        .expect("journal a");
    let other_journal = journal::journals::create(&pool, user.id, "B", b"salt", b"dek", None, None)
        .await
        .expect("journal b");
    let first = journal::notebooks::create(&pool, user.id, home_journal.id, b"one", None)
        .await
        .expect("first notebook");
    let second = journal::notebooks::create(&pool, user.id, home_journal.id, b"two", None)
        .await
        .expect("second notebook");
    let elsewhere = journal::notebooks::create(&pool, user.id, other_journal.id, b"x", None)
        .await
        .expect("other notebook");

    let plain = entries::create(&pool, user.id, first.id, b"t", b"c", None, None, &[])
        .await
        .expect("plain");
    assert!(!plain.bookmarked);
    let marked = entries::create(&pool, user.id, first.id, b"t", b"c", None, Some(true), &[])
        .await
        .expect("marked");
    assert!(marked.bookmarked);
    let later = entries::create(&pool, user.id, second.id, b"t", b"c", None, None, &[])
        .await
        .expect("later");
    entries::update(&pool, user.id, later.id, None, None, None, Some(true))
        .await
        .expect("bookmark");
    assert!(
        entries::get(&pool, user.id, later.id)
            .await
            .expect("get later")
            .bookmarked
    );
    entries::create(&pool, user.id, elsewhere.id, b"t", b"c", None, Some(true), &[])
        .await
        .expect("foreign bookmark");

    let notebook_marks = entries::list(
        &pool,
        user.id,
        first.id,
        ListParams {
            bookmarked: true,
            ..params(ListSort::Created)
        },
    )
    .await
    .expect("notebook bookmarks");
    assert_eq!(
        notebook_marks
            .entries
            .iter()
            .map(|entry| entry.id)
            .collect::<Vec<_>>(),
        vec![marked.id]
    );

    let walk = async |sort: ListSort| {
        let mut seen = Vec::new();
        let mut cursor = None;
        let mut cursor_date = None;
        loop {
            let page = entries::list_journal_bookmarks(
                &pool,
                user.id,
                home_journal.id,
                BookmarkListParams {
                    sort,
                    order: ListOrder::Desc,
                    cursor,
                    cursor_date,
                    limit: 1,
                },
            )
            .await
            .expect("journal bookmarks");
            seen.extend(page.entries.iter().map(|entry| entry.id));
            if page.next_cursor.is_none() {
                break;
            }
            cursor = page.next_cursor;
            cursor_date = page.next_cursor_date;
        }
        seen
    };
    assert_eq!(walk(ListSort::Created).await, vec![later.id, marked.id]);
    assert_eq!(walk(ListSort::EntryDate).await, vec![later.id, marked.id]);

    entries::update(&pool, user.id, marked.id, None, None, None, Some(false))
        .await
        .expect("unbookmark");
    assert_eq!(walk(ListSort::Created).await, vec![later.id]);
}
