import { apiFetch } from './http';

export const login = () => '/login';
export const journals = () => '/journals';
export const journal = (id: string) => `/journals/${id}`;
export const journalNotebook = (journalId: string, notebookId: string) =>
	`/journals/${journalId}/notebook/${notebookId}`;
export const journalEntry = (journalId: string, notebookId: string, entryId: string) =>
	`/journals/${journalId}/notebook/${notebookId}/entry/${entryId}`;

export const health = () => '/health';
export const appConfig = () => '/api/app-config';
export const google = (next?: string) =>
	next ? `/api/auth/google?next=${encodeURIComponent(next)}` : '/api/auth/google';
export const googleCallback = () => '/api/auth/google/callback';
export const logout = () => '/api/auth/logout';
export const passwordLogin = () => '/api/auth/login';
export const passwordSignup = () => '/api/auth/signup';
export const user = () => '/api/user';
export const journalCollection = () => '/api/journals';
export const journalItem = (id: string) => `/api/journals/${id}`;
export const journalNotebooks = (journalId: string) => `/api/journals/${journalId}/notebooks`;
export const notebook = (id: string) => `/api/notebooks/${id}`;
export const notebookEntries = (notebookId: string) => `/api/notebooks/${notebookId}/entries`;
export const entry = (id: string) => `/api/entries/${id}`;
export const entryTags = (id: string) => `/api/entries/${id}/tags`;
export const journalBookmarks = (journalId: string) => `/api/journals/${journalId}/bookmarks`;
export const journalTags = (journalId: string) => `/api/journals/${journalId}/tags`;
export const tag = (id: string) => `/api/tags/${id}`;

export type ApiAppConfig = {
	disable_user_signup: boolean;
	disable_password_form: boolean;
	disable_google_login: boolean;
};

export type ApiUser = {
	id: string;
	name: string;
	username: string | null;
	email: string | null;
	google_email: string | null;
	google_avatar_url: string | null;
};

export type ApiJournal = {
	id: string;
	user_id: string;
	name: string;
	key_salt: string;
	encrypted_dek: string;
	passphrase_hint: string | null;
	mask: boolean;
	theme: string;
	total_journal_size: number;
	size_last_calculated_at: string | null;
	created_at: string;
	updated_at: string | null;
};

export type ApiNotebook = {
	id: string;
	journal_id: string;
	name: string;
	icon: string | null;
	template_entry_content: string | null;
	total_notebook_size: number;
	size_last_calculated_at: string | null;
	created_at: string;
	updated_at: string | null;
};

export type ApiEntrySummary = {
	id: string;
	notebook_id: string;
	title: string;
	entry_date: string;
	bookmarked: boolean;
	tag_ids: string[];
	created_at: string;
	updated_at: string | null;
};

export type ApiTag = {
	id: string;
	journal_id: string;
	label: string;
	label_hash: string;
	created_at: string;
	updated_at: string | null;
};

export type ApiEntry = ApiEntrySummary & {
	content: string;
};

export type EntryOrder = 'asc' | 'desc';

export type EntrySort = 'created' | 'entry_date';

export type ApiEntryPage = {
	entries: ApiEntrySummary[];
	next_cursor: string | null;
	next_cursor_date: string | null;
};

export const getAppConfig = (fetcher?: typeof fetch) =>
	apiFetch<ApiAppConfig>(appConfig(), {}, fetcher);
export const getUser = (fetcher?: typeof fetch) => apiFetch<ApiUser>(user(), {}, fetcher);
export const logoutUser = () => apiFetch<void>(logout(), { method: 'POST' });
export const loginWithPassword = (body: { username: string; password: string }) =>
	apiFetch<ApiUser>(passwordLogin(), {
		method: 'POST',
		body: JSON.stringify(body)
	});
export const signupWithPassword = (body: { username: string; password: string }) =>
	apiFetch<ApiUser>(passwordSignup(), {
		method: 'POST',
		body: JSON.stringify(body)
	});

export const listJournals = () => apiFetch<ApiJournal[]>(journalCollection());
export const getJournal = (id: string) => apiFetch<ApiJournal>(journalItem(id));
export const createJournal = (body: {
	name: string;
	key_salt: string;
	encrypted_dek: string;
	passphrase_hint?: string;
	theme?: string;
}) =>
	apiFetch<ApiJournal>(journalCollection(), {
		method: 'POST',
		body: JSON.stringify(body)
	});
export const updateJournal = (
	id: string,
	body: {
		name?: string;
		passphrase_hint?: string;
		mask?: boolean;
		theme?: string;
		key_salt?: string;
		encrypted_dek?: string;
	}
) =>
	apiFetch<ApiJournal>(journalItem(id), {
		method: 'PATCH',
		body: JSON.stringify(body)
	});

export const listNotebooks = (journalId: string) =>
	apiFetch<ApiNotebook[]>(journalNotebooks(journalId));
export const createNotebook = (journalId: string, body: { name: string; icon?: string }) =>
	apiFetch<ApiNotebook>(journalNotebooks(journalId), {
		method: 'POST',
		body: JSON.stringify(body)
	});
export const updateNotebook = (
	id: string,
	body: { name?: string; icon?: string; template_entry_content?: string | null }
) =>
	apiFetch<ApiNotebook>(notebook(id), {
		method: 'PATCH',
		body: JSON.stringify(body)
	});
export const deleteNotebook = (id: string) => apiFetch<void>(notebook(id), { method: 'DELETE' });

export const listEntries = (
	notebookId: string,
	params: {
		cursor?: string | null;
		cursorDate?: string | null;
		sort?: EntrySort;
		order?: EntryOrder;
		tags?: string[];
		bookmarked?: boolean;
		limit?: number;
	} = {}
) => {
	const search = new URLSearchParams();
	if (params.cursor) search.set('cursor', params.cursor);
	if (params.cursorDate) search.set('cursor_date', params.cursorDate);
	if (params.sort) search.set('sort', params.sort);
	if (params.tags?.length) search.set('tags', params.tags.join(','));
	if (params.bookmarked) search.set('bookmarked', 'true');
	if (params.order) search.set('order', params.order);
	if (params.limit) search.set('limit', String(params.limit));
	const query = search.toString();
	return apiFetch<ApiEntryPage>(
		query ? `${notebookEntries(notebookId)}?${query}` : notebookEntries(notebookId)
	);
};
export const listJournalBookmarks = (
	journalId: string,
	params: {
		cursor?: string | null;
		cursorDate?: string | null;
		sort?: EntrySort;
		order?: EntryOrder;
		limit?: number;
	} = {}
) => {
	const search = new URLSearchParams();
	if (params.cursor) search.set('cursor', params.cursor);
	if (params.cursorDate) search.set('cursor_date', params.cursorDate);
	if (params.sort) search.set('sort', params.sort);
	if (params.order) search.set('order', params.order);
	if (params.limit) search.set('limit', String(params.limit));
	const query = search.toString();
	return apiFetch<ApiEntryPage>(
		query ? `${journalBookmarks(journalId)}?${query}` : journalBookmarks(journalId)
	);
};
export const getEntry = (id: string) => apiFetch<ApiEntry>(entry(id));
export const createEntry = (
	notebookId: string,
	body: {
		title: string;
		content: string;
		entry_date?: string;
		bookmarked?: boolean;
		tag_ids?: string[];
	}
) =>
	apiFetch<ApiEntry>(notebookEntries(notebookId), {
		method: 'POST',
		body: JSON.stringify(body)
	});
const KEEPALIVE_MAX_BYTES = 60_000;

export const updateEntry = (
	id: string,
	body: { title?: string; content?: string; entry_date?: string; bookmarked?: boolean },
	opts?: { keepalive?: boolean }
) => {
	const payload = JSON.stringify(body);
	return apiFetch<void>(entry(id), {
		method: 'PATCH',
		body: payload,
		keepalive: Boolean(opts?.keepalive) && payload.length <= KEEPALIVE_MAX_BYTES
	});
};
export const deleteEntry = (id: string) => apiFetch<void>(entry(id), { method: 'DELETE' });
export const setEntryTags = (id: string, tagIds: string[]) =>
	apiFetch<void>(entryTags(id), {
		method: 'PUT',
		body: JSON.stringify({ tag_ids: tagIds })
	});

export const listTags = (journalId: string) => apiFetch<ApiTag[]>(journalTags(journalId));
/** Returns the existing tag when the journal already has one with `label_hash`. */
export const createTag = (journalId: string, body: { label: string; label_hash: string }) =>
	apiFetch<ApiTag>(journalTags(journalId), {
		method: 'POST',
		body: JSON.stringify(body)
	});
export const updateTag = (id: string, body: { label: string; label_hash: string }) =>
	apiFetch<ApiTag>(tag(id), {
		method: 'PATCH',
		body: JSON.stringify(body)
	});
export const deleteTag = (id: string) => apiFetch<void>(tag(id), { method: 'DELETE' });
