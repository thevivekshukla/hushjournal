<script lang="ts">
	import { Popover } from 'bits-ui';
	import { normalizeTagLabel } from '$lib/crypto';
	import { journal, type Entry } from '$lib/journal.svelte';

	let { entry, journalId }: { entry: Entry; journalId: string } = $props();

	let open = $state(false);
	let query = $state('');
	let busy = $state(false);
	let error = $state('');

	const tags = $derived(journal.tagsFor(journalId));
	const key = $derived(normalizeTagLabel(query));
	const matches = $derived(
		key ? tags.filter((tag) => normalizeTagLabel(tag.label).includes(key)) : tags
	);
	const exact = $derived(
		key ? tags.find((tag) => normalizeTagLabel(tag.label) === key) : undefined
	);

	function toggle(tagId: string) {
		const current = journal.entry(entry.id)?.tagIds ?? entry.tagIds;
		journal.setEntryTags(
			entry.id,
			current.includes(tagId) ? current.filter((id) => id !== tagId) : [...current, tagId]
		);
	}

	function add(tagId: string) {
		const current = journal.entry(entry.id)?.tagIds ?? entry.tagIds;
		if (!current.includes(tagId)) journal.setEntryTags(entry.id, [...current, tagId]);
	}

	async function create() {
		if (!key || busy) return;
		busy = true;
		error = '';
		try {
			const tag = await journal.createTag(journalId, query);
			add(tag.id);
			query = '';
		} catch (cause) {
			error = cause instanceof Error ? cause.message : 'Could not create the tag.';
		} finally {
			busy = false;
		}
	}

	function onKeydown(event: KeyboardEvent) {
		if (event.key !== 'Enter' || !key) return;
		event.preventDefault();
		if (exact) {
			add(exact.id);
			query = '';
		} else {
			void create();
		}
	}

	function onOpenChange(next: boolean) {
		if (next) return;
		query = '';
		error = '';
	}
</script>

<Popover.Root bind:open {onOpenChange}>
	<Popover.Trigger
		type="button"
		class="btn gap-1 btn-ghost px-2 text-base-content/60 btn-xs"
		aria-label="Edit tags"
	>
		<span class="icon-[lucide--tag] size-3.5"></span>
		Tag
	</Popover.Trigger>
	<Popover.Portal>
		<Popover.Content
			class="z-50 w-64 rounded-xl border border-base-300 bg-base-100 p-2 shadow-lg"
			sideOffset={8}
			align="start"
		>
			<input
				class="input w-full input-sm"
				type="text"
				placeholder="Find or create a tag"
				aria-label="Tag name"
				autocomplete="off"
				maxlength={64}
				bind:value={query}
				onkeydown={onKeydown}
			/>
			<ul class="mt-2 max-h-56 scrollbar-thin overflow-y-auto">
				{#each matches as tag (tag.id)}
					{@const checked = entry.tagIds.includes(tag.id)}
					<li>
						<button
							type="button"
							class="flex w-full cursor-pointer items-center gap-2 rounded-lg px-2 py-1.5 text-left text-sm hover:bg-base-200"
							aria-pressed={checked}
							onclick={() => toggle(tag.id)}
						>
							<span class={['icon-[lucide--check] size-4 shrink-0', !checked && 'invisible']}
							></span>
							<span class="truncate">{tag.label}</span>
						</button>
					</li>
				{/each}
				{#if key && !exact}
					<li>
						<button
							type="button"
							class="flex w-full cursor-pointer items-center gap-2 rounded-lg px-2 py-1.5 text-left text-sm hover:bg-base-200"
							onclick={() => void create()}
							disabled={busy}
						>
							<span class="icon-[lucide--plus] size-4 shrink-0"></span>
							<span class="truncate">Create “{query.trim()}”</span>
						</button>
					</li>
				{:else if tags.length === 0}
					<li class="px-2 py-1.5 text-sm text-base-content/60">No tags yet. Type to create one.</li>
				{/if}
			</ul>
			{#if error}
				<p class="mt-1 px-2 text-xs text-error">{error}</p>
			{/if}
		</Popover.Content>
	</Popover.Portal>
</Popover.Root>
