<script lang="ts">
	import { onMount } from 'svelte';
	import { watchJournalInactivity } from '$lib/inactivity';
	import { journal } from '$lib/journal.svelte';
	import { session } from '$lib/session.svelte';
	import './layout.css';

	let { children } = $props();
	let idleLocks = $state(0);

	function lockJournal() {
		// Discard local form drafts and any dialogs rendered in portals.
		idleLocks++;
		journal.lockNow();
	}

	$effect(() => {
		if (!session.unlockedJournalId) return;
		return watchJournalInactivity(lockJournal);
	});

	function onKeydown(event: KeyboardEvent) {
		if (!session.unlockedJournalId) return;
		if (!(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey) return;
		if (event.key.toLowerCase() !== 'l') return;
		event.preventDefault();
		lockJournal();
	}

	onMount(() => {
		void session.hydrate();
	});
</script>

<svelte:window onkeydowncapture={onKeydown} />

<svelte:head>
	<title>HushJournal</title>
</svelte:head>

<div class="min-h-dvh bg-base-100 font-sans text-base-content">
	{#if !session.ready}
		<div class="flex min-h-dvh items-center justify-center text-sm text-base-content/50">
			Loading…
		</div>
	{:else}
		{#key idleLocks}
			{@render children()}
		{/key}
	{/if}
</div>
