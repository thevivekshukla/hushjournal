<script lang="ts">
	import Modal from '$lib/components/Modal.svelte';
	import { journal } from '$lib/journal.svelte';

	let {
		open = $bindable(false),
		journalId,
		theme
	}: {
		open?: boolean;
		journalId: string;
		theme?: string;
	} = $props();

	let newLabel = $state('');
	let editingId = $state<string | null>(null);
	let editLabel = $state('');
	let deletingId = $state<string | null>(null);
	let busy = $state(false);
	let error = $state('');

	const tags = $derived(journal.tagsFor(journalId));

	async function run(action: () => Promise<void>, fallback: string) {
		busy = true;
		error = '';
		try {
			await action();
		} catch (cause) {
			error = cause instanceof Error ? cause.message : fallback;
		} finally {
			busy = false;
		}
	}

	function create(event: SubmitEvent) {
		event.preventDefault();
		void run(async () => {
			await journal.createTag(journalId, newLabel);
			newLabel = '';
		}, 'Could not create the tag.');
	}

	function startEdit(id: string, label: string) {
		deletingId = null;
		editingId = id;
		editLabel = label;
		error = '';
	}

	function saveEdit(event: SubmitEvent) {
		event.preventDefault();
		const id = editingId;
		if (!id) return;
		void run(async () => {
			await journal.renameTag(id, editLabel);
			editingId = null;
		}, 'Could not rename the tag.');
	}

	function confirmDelete(id: string) {
		void run(async () => {
			await journal.deleteTag(id);
			deletingId = null;
		}, 'Could not delete the tag.');
	}
</script>

<Modal bind:open title="Tags" description="Tag names are encrypted before they are stored." {theme}>
	<form class="flex gap-2" onsubmit={create}>
		<label class="sr-only" for="new-tag-label">New tag</label>
		<input
			id="new-tag-label"
			name="label"
			class="input flex-1 input-sm"
			type="text"
			placeholder="New tag"
			autocomplete="off"
			maxlength={64}
			bind:value={newLabel}
		/>
		<button type="submit" class="btn btn-neutral btn-sm" disabled={busy || !newLabel.trim()}>
			Add
		</button>
	</form>
	<ul class="flex flex-col">
		{#each tags as tag (tag.id)}
			<li class="flex min-h-10 items-center gap-2 border-b border-base-300 py-1 last:border-b-0">
				{#if editingId === tag.id}
					<form class="flex flex-1 items-center gap-2" onsubmit={saveEdit}>
						<label class="sr-only" for="edit-tag-label">Tag name</label>
						<!-- svelte-ignore a11y_autofocus -->
						<input
							id="edit-tag-label"
							name="label"
							class="input flex-1 input-sm"
							type="text"
							autocomplete="off"
							maxlength={64}
							bind:value={editLabel}
							autofocus
						/>
						<button type="submit" class="btn btn-neutral btn-sm" disabled={busy}>Save</button>
						<button type="button" class="btn btn-ghost btn-sm" onclick={() => (editingId = null)}>
							Cancel
						</button>
					</form>
				{:else if deletingId === tag.id}
					<p class="flex-1 text-sm">Delete “{tag.label}” and remove it from every note?</p>
					<button
						type="button"
						class="btn btn-error btn-sm"
						onclick={() => confirmDelete(tag.id)}
						disabled={busy}
					>
						Delete
					</button>
					<button type="button" class="btn btn-ghost btn-sm" onclick={() => (deletingId = null)}>
						Cancel
					</button>
				{:else}
					<span class="flex-1 truncate text-sm">{tag.label}</span>
					<button
						type="button"
						class="btn btn-circle btn-ghost btn-xs"
						aria-label="Rename tag {tag.label}"
						onclick={() => startEdit(tag.id, tag.label)}
					>
						<span class="icon-[lucide--pencil] size-3.5"></span>
					</button>
					<button
						type="button"
						class="btn btn-circle btn-ghost text-error btn-xs"
						aria-label="Delete tag {tag.label}"
						onclick={() => {
							editingId = null;
							deletingId = tag.id;
						}}
					>
						<span class="icon-[lucide--trash-2] size-3.5"></span>
					</button>
				{/if}
			</li>
		{:else}
			<li class="py-2 text-sm text-base-content/60">No tags yet.</li>
		{/each}
	</ul>
	{#if error}
		<p class="text-sm text-error">{error}</p>
	{/if}
</Modal>
