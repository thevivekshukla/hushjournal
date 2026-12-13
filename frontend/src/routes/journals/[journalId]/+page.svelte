<script lang="ts">
	import { page } from '$app/state';
	import BookmarkList from '$lib/components/BookmarkList.svelte';

	const journalId = $derived(page.params.journalId ?? '');
</script>

<div class="flex min-h-0 flex-1 scrollbar-thin flex-col items-center overflow-y-auto px-6 py-10">
	<div class="my-auto flex w-full flex-col items-center gap-10">
		<div class="flex flex-col items-center text-center">
			<span class="icon-[lucide--pen-line] size-8 text-base-content/30"></span>
			<p class="mt-3 font-serif text-xl">Pick a notebook to see notes.</p>
		</div>
		<BookmarkList {journalId} />
	</div>
</div>
