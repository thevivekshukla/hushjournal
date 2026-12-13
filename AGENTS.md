# HushJournal

End-to-end encrypted journal. The client encrypts with AES-256-GCM-SIV. The server stores ciphertext only and must never see, log, or decrypt user content.

Users sign in with Google OAuth2 or a username and password. A user has many Journals; a Journal has one or more Notebooks; a Notebook has many entries. An entry is encrypted `title` and encrypted `content`. New-entry titles default to today's date in this form: `7 Sep 2026` (set and encrypted on the client). Notebook `name` is also ciphertext. `notebooks.template_entry_content` is optional ciphertext (NULL when unset): the client decrypts it and, when present, uses that plaintext as the content of a new entry. An empty or missing template still creates an empty entry.

A Journal has many Tags; an entry has many tags (`entry_tags` join table, tags and entry from the same journal only). `tags.label` is ciphertext. `tags.label_hash` is a 32-byte HMAC-SHA256 computed on the client over the normalized label (trim, Unicode NFC, lowercase) with a key derived from the journal DEK via HKDF (`info = hushjournal:v1:tag.label_hash`). It must never be a plain (unkeyed) hash of the label, which the server could dictionary-attack. The server treats it as an opaque blob used only for equality: unique per `(journal_id, label_hash)`, so equal labels resolve to one tag.

Crypto material lives on the journal, not the user: `key_salt` and `encrypted_dek`. The server stores these as opaque blobs and must never try to unwrap them. Notebook rows belong to a journal (`journal_id`); entry rows belong to a notebook (`notebook_id`). Do not store plaintext for `journals.key_salt`, `journals.encrypted_dek`, `notebooks.name`, `notebooks.template_entry_content`, `entries.title`, `entries.content`, or `tags.label`. `journals.passphrase_hint` is optional plaintext (max 255 chars) so it can be shown before unlock; empty PATCH value clears it. `journals.mask` is a plaintext boolean (default false): when true, the client hides inactive notebook names (icons stay) and inactive entry titles. `journals.theme` is plaintext (`''` default, or one of 20 pinned palettes: `silk` / `cupcake` / `bumblebee` / `emerald` / `corporate` / `nord` / `lemonade` / `winter` / `caramellatte` / `retro` / `dim` / `forest` / `dracula` / `night` / `coffee` / `synthwave` / `abyss` / `luxury` / `halloween` / `sunset`): it recolors that journal's pages and does not change login or the journal list silk/dim toggle. Radius and depth stay with silk/dim. `entries.entry_date` is a plaintext calendar date (default creation date) shown in the editor. `entries.bookmarked` is a plaintext boolean (default false): bookmarked entries are listed on the Journal page (all notebooks) and the Notebook page (that notebook), and the entry list can filter to bookmarks only.

## Backend

Rust workspace under `backend/`. Edition 2024. Stack: Axum, SQLx, Postgres.

```
backend/
  bin/hushjournal/  # API binary; mount crate routers from src/main.rs
  errors/           # AppError and HTTP error mapping
  db/               # pool, AppState, SQLx migrations
  utils/            # config, Axum session extractors, shared reqwest client, generate_uuid
  user/             # user row types and Postgres queries
  user_json/        # Axum JSON handlers / router for user and auth APIs
  journal/          # journal, notebook, and entry row types and Postgres queries
  journal_json/     # Axum JSON handlers / router for journals, notebooks, and entries
```

- `cargo run` from `backend/` should start the API (`default-members` is `bin/hushjournal`).
- Shared outbound HTTP uses `utils::reqwest_client()` (a process-wide `reqwest::Client`). Do not create additional reqwest clients.
- Domain DB access lives in entity crates (`user`, `journal`). `journal` covers journals, notebooks, and entries together. REST handlers for those entities live in `*_json` crates and are `.nest("/api", ...)` from `bin/hushjournal/src/main.rs`. `*_json` routers must not include the `/api` prefix themselves. Keep `/health`, `GET /`, and server wiring in `main.rs` (health stays outside `/api`).
- Journal REST: `/journals`, `/journals/{id}/notebooks`, `/notebooks/{id}/entries` for collections; `/journals/{id}`, `/notebooks/{id}`, `/entries/{id}` for a single row. All require a session. BYTEA ciphertext is JSON standard-base64. `entries.entry_date` is plaintext ISO `YYYY-MM-DD` (editable; omitted create uses the database default). List entries omit `content` and return a cursor page `{ entries, next_cursor, next_cursor_date }`. Query params: `sort=created|entry_date` (default `created`, ordered by `id` (UUIDv7); `entry_date` orders by `(entry_date, id)`), `order=asc|desc` (default desc), `cursor` (entry id), `cursor_date` (required with `cursor` when `sort=entry_date`; pass back `next_cursor_date`, which is null for `created`), `limit` (1–100, default 50), `tags` (comma-separated tag ids, at most 20; entries must have all of them), `bookmarked=true` (bookmarked entries only). Entry rows (list, get, create) include `tag_ids` (sorted) and `bookmarked`. `POST /notebooks/{id}/entries` accepts optional `tag_ids` and `bookmarked`. `GET /journals/{id}/bookmarks` returns the same cursor page for bookmarked entries across every notebook in the journal (same `sort`, `order`, `cursor`, `cursor_date`, `limit`; no `tags`). `GET /entries/{id}` returns the body. `PATCH /entries/{id}` (`title`, `content`, `entry_date`, `bookmarked`) returns 204 with no body. Do not log ciphertext.
- Tag REST: `GET`/`POST /journals/{id}/tags`, `PATCH`/`DELETE /tags/{id}`, `PUT /entries/{id}/tags` `{ tag_ids }` (replaces the set, at most 50, 204). POST and PATCH take `{ label, label_hash }` (base64). POST returns 201 for a new tag, or 200 with the existing tag when the journal already has that `label_hash`. PATCH returns 409 on a hash clash. Unknown or other-journal tag ids return 400 `"unknown tag"`. Do not log labels or label hashes.
- Write SQLx queries in-place at the call site. Do not abstract SQL into shared consts, macros, or concatenated column lists. If a query is too long for a normal editor width, break it across multiple lines in a raw string (`r#"..."#`). Keep short queries on one line.
- Always use the type-checked SQLx macros (`query!`, `query_as!`, `query_scalar!`). Do not use `sqlx::query()`, `query_as()`, or `query_scalar()`. After adding or changing queries, run `just prepare` from the repo root against a migrated Postgres database and commit the `.sqlx` cache.
- Default API bind: `127.0.0.1:8000` (`HOST` / `PORT`). Do not change the default port to 3000.
- `APP_ORIGIN` is required: an http(s) origin with no path (e.g. `http://127.0.0.1:5173` for Vite, or `https://hushjournal.com` in production). It prefixes post-login redirects and the Google OAuth callback `{APP_ORIGIN}/api/auth/google/callback`. Session cookies set `Secure` when it is https. It is not a CORS allowlist.
- `GOOGLE_LOGIN_OAUTH2` is optional: `client_id,client_secret` (comma-separated, first comma splits). When unset or empty, Google sign-in is off. Register `{APP_ORIGIN}/api/auth/google/callback` on the Google Cloud OAuth client (Vite local: `http://127.0.0.1:5173/api/auth/google/callback`).
- `DISABLE_USER_SIGNUP` (default false): when true, new accounts cannot be created (password signup and first-time Google login). Existing users can still sign in. `DISABLE_PASSWORD_FORM` (default false): when true, username/password sign-in and signup are rejected. Both are `"true"` / `"1"` or omitted/false. Public `GET /api/app-config` returns `{ disable_user_signup, disable_password_form, disable_google_login }` so the SPA can hide those UI paths. `disable_google_login` is true when Google OAuth secrets are not set.
- Google OAuth is the authorization-code flow. Start at `GET /api/auth/google` (optional `next` query, relative path only), callback at `GET /api/auth/google/callback`. After login, redirect to `APP_ORIGIN` plus `next` or `/journals`. Both Google routes return 400 `"google login is disabled"` when OAuth secrets are not set. Never log OAuth codes, tokens, or client secrets.
- Do not add CORS. The SPA is same-origin: Vite proxies `/api` in development, and production embeds the Vite build in the API binary. `APP_ORIGIN` is the public origin for OAuth and post-login redirects, not a CORS allowlist. Cross-origin browsers must not be able to call the API.
- Production static files live in `bin/hushjournal/static` (gitignored build output). `just build` from the repo root runs the frontend build, copies it there, then `cargo build --release`. The binary serves hashed assets from that tree and uses SvelteKit's `200.html` as the GET fallback for client routes. Keep `/health` and `/api` ahead of that fallback. `GET /` always 307s to `/login`.

## Postgres

- Image: `postgres:18` in `docker-compose.yml` at the repo root. The Compose project name stays `backend` so the existing Postgres volume stays attached.
- Mount the data volume at `/var/lib/postgresql` (Postgres 18 image), not `/var/lib/postgresql/data`.
- Migrations and SQL must work on Postgres 17+. Do not use Postgres 18-only functions such as `uuidv7()`.
- Do not publish host port `5432`. Use a non-default port (currently `58417:5432`) so it does not clash with other local Postgres instances.
- Timezone is UTC: database `timezone=UTC`, `timestamptz` columns, `now()` / `CURRENT_TIMESTAMP`.
- Primary keys are `UUID` with no column default. Inserts must supply `id` from the application with `utils::generate_uuid()` (UUIDv7). Do not use `gen_random_uuid()`, database `uuidv7()`, or UUIDv4. Pure join tables (`entry_tags`) use a composite primary key of their foreign keys instead.
- Tables that need timestamps use:

```sql
created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
updated_at TIMESTAMPTZ
```

- `updated_at` is NULL on insert. `set_updated_at()` sets it only when other columns change. After `CREATE TABLE`, attach it with `SELECT attach_updated_at_trigger('table_name');`. Do not set `updated_at` in application code.
- `entries.total_size` is `BIGINT NOT NULL DEFAULT 0` and is set by `set_entry_total_size` on INSERT/UPDATE to `octet_length(title) + octet_length(content)`. Do not set it in application code.
- `entries.entry_date` is plaintext `DATE NOT NULL DEFAULT CURRENT_DATE`. The client may send it on create/PATCH; omit it to keep the default. Do not encrypt it.
- `entries.bookmarked` is plaintext `BOOLEAN NOT NULL DEFAULT false`, with a partial index on `(notebook_id, id) WHERE bookmarked`.
- `notebooks.total_notebook_size` is `BIGINT NOT NULL DEFAULT 0`. `notebooks.size_last_calculated_at` is `TIMESTAMPTZ` NULL. Both are maintained by application cron, not triggers. Recalculate a notebook when any of its entries has `created_at` or `updated_at` after `size_last_calculated_at` (treat NULL as never calculated).
- `journals.total_journal_size` is `BIGINT NOT NULL DEFAULT 0`. `journals.size_last_calculated_at` is `TIMESTAMPTZ` NULL. Same cron, not triggers. Recalculate a journal when any of its notebooks has `created_at`, `updated_at`, or `size_last_calculated_at` after the journal's `size_last_calculated_at` (treat NULL as never calculated). Do not set either column in application CRUD. Spawn both jobs from `bin/hushjournal` with `tokio::spawn` (notebooks first, then journals, every 60s).
- Migrations live in `backend/db/migrations/` and are applied on API startup via `sqlx::migrate!()`.
- Sessions, cookies, and other short-lived scratch data go in the UNLOGGED `kv_store` table via `db::PgStore`. Do not add Redis. Do not store journal content, `key_salt`, or `encrypted_dek` there — UNLOGGED tables skip WAL and can be lost on crash.
- Backup with `hushjournal db-backup`. It runs `pg_dump -Fc` to `hushjournal-{YYYYMMDDTHHMMSSZ}.dump` in the current directory. `--path FILE` writes to that file instead and refuses to overwrite.
- `hushjournal env` writes a sample `.env` in the current directory (same defaults as `backend/.env.example`). If `.env` already exists it prints a message and does not overwrite.

## Sessions

- Auth is cookie sessions, not bearer tokens. Put a random session id in an HttpOnly `session` cookie; never store the raw id. SHA-256 the id and use that digest as the `PgStore` key (`session:<hex>`).
- Attach `user_id` and other session values with `Session::attach` / `Session::remove`. After `attach` on a new session, send `Set-Cookie` via `Session::cookie(cookie_secure)` (`Secure` when `APP_ORIGIN` is https). On logout / account delete, destroy the session and send `Session::removal_cookie(cookie_secure)`.
- Handlers extract `utils::Session` (optional login) or `utils::UserId` (required login, 401 if missing) through `FromRequestParts`. Do not read the raw cookie in handlers.
- Google login upserts by `google_account_id` (create if missing, update `google_email` / `google_avatar_url` / `last_login_at` on repeat login). Do not overwrite a user-edited `name` on subsequent Google logins. Username/password signup is `POST /auth/signup` `{ username, password }`; login is `POST /auth/login` with the same body. Both password routes return 400 `"password form is disabled"` when `DISABLE_PASSWORD_FORM` is true. Signup (password and first-time Google) returns 400 `"signup is disabled"` when `DISABLE_USER_SIGNUP` is true. Usernames are unique (stored lowercase, 3–32 `[a-z][a-z0-9_]*`). Hash passwords with Argon2id into `users.password_hash`; never return or log the password or hash. Google-only rows may have null `username` / `password_hash`. Inactive users (`is_active = false`) must not be signed in. `DELETE /api/user` deletes the `users` row (journals/notebooks/entries cascade). Profile edit (`PATCH /api/user`) may change `name` only for now.

## Product constraints

- Never add server-side encryption, decryption, or plaintext indexing of notebook names, notebook templates, entry titles, entry content, or tag labels.
- Prefer storing encrypted blobs as the client sent them.
- Ciphertext size limits (`octet_length`): notebook `name` and tag `label` 256 bytes, entry `title` 1 KiB, entry `content` and notebook `template_entry_content` 5 MiB. `template_entry_content` is NULL when the notebook has no template; a PATCH `null` clears it. Passphrase hint is plaintext `char_length` 255.

## Agent

- Do not use browser tools or CDP (screenshots, snapshots, clicks, `Runtime.evaluate`) unless the user explicitly asks. UI work is code-only until then.

## Frontend

SvelteKit SPA under `frontend/`. Full client render: `adapter-static` with `fallback: '200.html'`, and `ssr = false` in the root layout. Stack: Svelte 5 runes, Tailwind CSS 4, DaisyUI 5, bits-ui (dialogs and menus), Iconify Tailwind icons, Figtree + Literata.

```
frontend/
  src/routes/           # pages; no +server.js / +page.server.js
  src/lib/components/   # bits-ui wrappers and editor chrome
  src/lib/*.svelte.ts   # client session and encrypted journal state
```

- Use pnpm for all frontend package manager commands (`pnpm install`, `pnpm add`, `pnpm dev`, `pnpm check`). Do not use npm or yarn. Keep `pnpm-lock.yaml`; do not add `package-lock.json`.
- `just dev` from the repo root runs `pnpm dev` in `frontend/` (Vite, default 5173). `/api` is proxied to `http://127.0.0.1:8000`. Production: `just build` from the repo root embeds `frontend/build` into the API binary. `/` always redirects to `/login` (SvelteKit `load` in dev; Axum `GET /` in production). The login page has Google OAuth plus username/password Sign in and Sign up tabs. Hydrate `GET /api/app-config` with the session: hide the password form when `disable_password_form`, hide the Sign up tab when `disable_user_signup`, and hide Continue with Google when `disable_google_login`.
- Themes: DaisyUI `silk` (light) and `dim` (dark) for login and the journal list. Persist that choice in `localStorage` as `theme`. A journal may also store one of the pinned palettes in `layout.css` (colors only; radius stays silk/dim) and apply it on its own pages.
- The SPA talks to the REST API through the Vite `/api` proxy. Encrypt notebook names, notebook templates, entry titles, entry content, and tag labels with AES-256-GCM-SIV on the client before upload. Never send the journal passphrase or plaintext journal content to the API. Keep the unwrapped DEK in memory only. The notebook edit dialog opens a separate template dialog; saving there PATCHes `template_entry_content` only.
- Changing a journal passphrase re-wraps the existing DEK on the client with a new salt and PATCHes `key_salt` and `encrypted_dek` together. Do not rotate the DEK or re-encrypt notes. The server must not see the old or new passphrase. Routes: `/journals` lists journals; `/journals/[journalId]` is the unlocked journal; `/journals/[journalId]/notebook/[notebookId]` is the notebook; `/journals/[journalId]/notebook/[notebookId]/entry/[entryId]` is the entry editor.
- Default new-entry title is today's date: `7 Sep 2026`. Show `entry_date` to the left of the Saved/Saving status in the editor; clicking it opens a calendar to change the date.
- The editor toolbar has a bookmark toggle. Bookmark lists on the Journal and Notebook landing pages live in `journal.bookmarks`, separate from the paginated `journal.entries`. Mask hides their titles too.
- Ctrl+L (Cmd+L on macOS) locks the open journal in place from anywhere, including inputs: same path as the inactivity lock (`journal.lockNow()`), which seals pending drafts and shows that journal's unlock screen.
- Use bits-ui for dialogs, dropdowns, and other focus-trap widgets. Use DaisyUI classes for visual styling. Prefer Iconify `icon-[lucide--…]` classes over per-icon Svelte packages.
