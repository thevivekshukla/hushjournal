<script lang="ts">
	import * as api from '$lib/api';
	import Loader from '$lib/components/Loader.svelte';
	import { formatEntryDate, journal, parseIsoDate } from '$lib/journal.svelte';
	import { untrack } from 'svelte';

	let { journalId, notebookId }: { journalId: string; notebookId?: string } = $props();

	const maskOn = $derived(journal.getJournal(journalId)?.mask === true);
	const notebooks = $derived(
		new Map(journal.notebooksFor(journalId).map((notebook) => [notebook.id, notebook]))
	);
	const scope = $derived(notebookId ? { notebookId } : { journalId });

	$effect(() => {
		const target = scope;
		const sort = journal.entrySort;
		const order = journal.entryOrder;
		untrack(() => {
			void journal.loadBookmarks(target, { sort, order });
		});
	});

	function loadMore() {
		void journal.loadBookmarks(scope, { append: true });
	}
</script>

<section class="w-full max-w-md text-left" aria-labelledby="bookmarks-heading">
	<h2
		id="bookmarks-heading"
		class="flex items-center gap-2 px-3 pb-2 text-xs tracking-wide text-base-content/50 uppercase"
	>
		<span class="icon-[lucide--bookmark] size-3.5"></span>
		Bookmarks
	</h2>
	{#if journal.loadingBookmarks && journal.bookmarks.length === 0}
		<div class="flex justify-center py-6">
			<Loader label="Loading bookmarks" size="sm" />
		</div>
	{:else if journal.bookmarks.length === 0}
		<p class="px-3 py-4 text-sm text-base-content/60">
			No bookmarks yet. Bookmark a note from its toolbar to find it here.
		</p>
	{:else}
		<ul class="flex flex-col">
			{#each journal.bookmarks as entry (entry.id)}
				{@const notebook = notebookId ? undefined : notebooks.get(entry.notebookId)}
				<li>
					<a
						href={api.journalEntry(journalId, entry.notebookId, entry.id)}
						data-sveltekit-noscroll
						class="flex items-center gap-3 rounded-xl px-3 py-2.5 text-sm transition-colors hover:bg-base-200/70"
						aria-label={maskOn ? 'Note' : entry.title}
					>
						{#if notebook}
							<span class={[notebook.icon, 'size-4 shrink-0 text-base-content/60']}></span>
						{/if}
						<span class="min-w-0 flex-1">
							{#if maskOn}
								<span class="my-1 block h-3 w-28 rounded-full bg-base-content/20"></span>
							{:else}
								<span class="block truncate font-medium">{entry.title}</span>
							{/if}
							<span class="block truncate text-xs text-base-content/50">
								{formatEntryDate(parseIsoDate(entry.entryDate))}{#if notebook && !maskOn}
									· {notebook.name}{/if}
							</span>
						</span>
					</a>
				</li>
			{/each}
		</ul>
		{#if journal.bookmarksHasMore}
			<button
				type="button"
				class="btn mt-2 w-full rounded-full btn-ghost btn-sm"
				onclick={loadMore}
				disabled={journal.loadingBookmarks}
			>
				{journal.loadingBookmarks ? 'Loading…' : 'Load more'}
			</button>
		{/if}
	{/if}
</section>
