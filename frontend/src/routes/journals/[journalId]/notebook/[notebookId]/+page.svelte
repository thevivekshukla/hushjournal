<script lang="ts">
	import { goto } from '$app/navigation';
	import { page } from '$app/state';
	import * as api from '$lib/api';
	import BookmarkList from '$lib/components/BookmarkList.svelte';
	import { formatEntryDate, journal } from '$lib/journal.svelte';

	let busy = $state(false);

	const journalId = $derived(page.params.journalId ?? '');
	const notebookId = $derived(page.params.notebookId ?? '');

	async function writeToday() {
		if (!notebookId) return;
		busy = true;
		try {
			await journal.flush();
			const entry = await journal.createEntry(notebookId, formatEntryDate());
			await goto(api.journalEntry(journalId, notebookId, entry.id));
		} catch (cause) {
			journal.error = cause instanceof Error ? cause.message : 'Could not create a note.';
		} finally {
			busy = false;
		}
	}
</script>

<div class="flex min-h-0 flex-1 scrollbar-thin flex-col items-center overflow-y-auto px-6 py-10">
	<div class="my-auto flex w-full flex-col items-center gap-10">
		<div class="flex flex-col items-center text-center">
			<span class="icon-[lucide--pen-line] size-8 text-base-content/30"></span>
			<p class="mt-3 font-serif text-xl">Pick an entry, or start today’s page.</p>
			<button
				type="button"
				class="btn mt-4 rounded-full btn-neutral"
				onclick={() => void writeToday()}
				disabled={busy}
			>
				Write today
			</button>
		</div>
		<BookmarkList {journalId} {notebookId} />
	</div>
</div>
