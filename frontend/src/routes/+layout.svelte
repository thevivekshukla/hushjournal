<script lang="ts">
	import { onMount } from 'svelte';
	import { watchJournalInactivity } from '$lib/inactivity';
	import { journal } from '$lib/journal.svelte';
	import { session } from '$lib/session.svelte';
	import './layout.css';

	let { children } = $props();
	let idleLocks = $state(0);

	$effect(() => {
		if (!session.unlockedJournalId) return;
		return watchJournalInactivity(() => {
			// Discard local form drafts and any dialogs rendered in portals.
			idleLocks++;
			journal.lockAfterInactivity();
		});
	});

	onMount(() => {
		void session.hydrate();
	});
</script>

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
