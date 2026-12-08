<script lang="ts">
	// Orgetorix build: the Server page. Reads the admins' server feed, shows
	// each server's live status, news and known issues, and checks the active
	// profile against it (modpack version, extra client mods).
	import * as api from '$lib/api';
	import type { Compat, FeedServer, ServerFeed, ServerStatus } from '$lib/api/orgetorixServer';
	import Button from '$lib/components/ui/Button.svelte';
	import InputField from '$lib/components/ui/InputField.svelte';
	import Link from '$lib/components/ui/Link.svelte';
	import ModpackRemovalsDialog from '$lib/components/dialogs/ModpackRemovalsDialog.svelte';
	import { PersistedState } from '$lib/state/persisted-state.svelte';
	import profiles from '$lib/state/profile.svelte';
	import * as modpackUpdates from '$lib/state/modpackRemovals.svelte';
	import { pushInfoToast } from '$lib/toast';
	import type { ProfileMod } from '$lib/types';
	import Icon from '@iconify/svelte';
	import { untrack } from 'svelte';

	type LiveStatus =
		| { state: 'loading' }
		| { state: 'online'; status: ServerStatus }
		| { state: 'offline'; error: string };

	const feedSource = new PersistedState('orgetorixServerFeed', '');

	let sourceInput = $state(feedSource.current);
	let feed: ServerFeed | null = $state(null);
	let feedError: string | null = $state(null);
	let loading = $state(false);

	let live: Record<number, LiveStatus> = $state({});
	let compat: Record<number, Compat | null> = $state({});
	let packMods: Record<number, ProfileMod | null> = $state({});
	let switching: number | null = $state(null);

	async function loadFeed() {
		const source = feedSource.current.trim();
		if (source === '') {
			feed = null;
			return;
		}

		loading = true;
		feedError = null;
		try {
			const result = await api.orgetorixServer.fetchFeed(source);
			if (!Array.isArray(result?.servers)) {
				throw 'The feed has no "servers" list.';
			}
			feed = result;
		} catch (err) {
			feed = null;
			feedError = typeof err === 'string' ? err : 'Could not load the server feed.';
		} finally {
			loading = false;
		}

		if (feed) {
			refreshStatus();
			await refreshCompat();
		}
	}

	function refreshStatus() {
		feed?.servers.forEach(async (server, i) => {
			if (!server.address) return;
			live[i] = { state: 'loading' };
			try {
				live[i] = {
					state: 'online',
					status: await api.orgetorixServer.queryStatus(server.address)
				};
			} catch (err) {
				live[i] = {
					state: 'offline',
					error: typeof err === 'string' ? err : "The server didn't answer."
				};
			}
		});
	}

	async function refreshCompat() {
		if (!feed) return;

		const result = await api.profile.query({
			searchTerm: '',
			includeCategories: [],
			excludeCategories: [],
			includeNsfw: true,
			includeDeprecated: true,
			includeEnabled: true,
			includeDisabled: true,
			sortBy: 'custom',
			sortOrder: 'ascending',
			maxCount: null
		});

		for (const [i, server] of feed.servers.entries()) {
			if (!server.modpack) {
				compat[i] = null;
				continue;
			}

			const wanted = server.modpack.trim().toLowerCase();
			packMods[i] =
				result.mods.find((mod) => `${mod.data.author}-${mod.data.name}`.toLowerCase() === wanted) ??
				null;

			try {
				compat[i] = await api.orgetorixServer.checkCompat(server);
			} catch {
				compat[i] = null;
			}
		}
	}

	async function switchVersion(i: number, server: FeedServer) {
		const pack = packMods[i];
		const version = pack?.data.versions.find((v) => v.name === server.modpackVersion);
		if (!pack || !version) return;

		switching = i;
		try {
			const changed = await modpackUpdates.changeModVersion({
				packageUuid: pack.data.uuid,
				versionUuid: version.uuid,
				backend: pack.data.backend
			});
			if (changed) {
				pushInfoToast({
					message: `${pack.data.name} is now on ${server.modpackVersion}, the server's version.`
				});
			}
			await refreshCompat();
		} finally {
			switching = null;
		}
	}

	function useSource() {
		feedSource.current = sourceInput.trim();
		loadFeed();
	}

	async function copyAddress(address: string) {
		await navigator.clipboard.writeText(address);
		pushInfoToast({ message: 'Server address copied.' });
	}

	$effect(() => {
		profiles.active; // re-check when the profile changes
		untrack(() => {
			if (feed) refreshCompat();
			else loadFeed();
		});
	});
</script>

<div class="flex grow flex-col overflow-y-auto px-6 py-4">
	<div class="mb-4 flex items-center gap-2">
		<h1 class="text-primary-800 mr-auto text-2xl font-bold dark:text-white">Servers</h1>
		{#if feed}
			<Button color="primary" icon="mdi:refresh" {loading} onclick={loadFeed}>Refresh</Button>
		{/if}
	</div>

	<details
		class="text-primary-600 dark:text-primary-300 mb-4"
		open={feedSource.current === '' || feedError !== null}
	>
		<summary class="cursor-pointer text-sm">Server feed</summary>
		<div class="mt-2 flex gap-2">
			<InputField
				class="grow"
				bind:value={sourceInput}
				placeholder="Feed URL from your server admins, or a file path"
				onsubmit={useSource}
			/>
			<Button onclick={useSource}>Load</Button>
		</div>
		<p class="mt-1 text-xs">
			Server admins publish a small JSON file with their servers, news and known issues. Paste its
			link here.
		</p>
	</details>

	{#if feedError}
		<div class="mb-4 rounded-lg border border-red-500 p-3 text-red-600 dark:text-red-400">
			<Icon icon="mdi:alert-circle" class="mr-1 inline" />
			{feedError}
		</div>
	{/if}

	{#if feed}
		{#each feed.servers as server, i (i)}
			{@const status = live[i]}
			{@const check = compat[i]}
			{@const blocked = check?.extraMods.filter((mod) => mod.status === 'blocked') ?? []}
			{@const unlisted = check?.extraMods.filter((mod) => mod.status === 'unlisted') ?? []}
			{@const allowed = check?.extraMods.filter((mod) => mod.status === 'allowed') ?? []}

			<section
				class="border-primary-300 dark:border-primary-700 text-primary-700 dark:text-primary-300 mb-4 rounded-xl border p-4"
			>
				<!-- header: name, live status, actions -->
				<div class="flex flex-wrap items-center gap-x-3 gap-y-2">
					<h2 class="text-primary-800 text-xl font-semibold dark:text-white">{server.name}</h2>

					{#if server.status === 'maintenance'}
						<span
							class="rounded-full bg-yellow-500/20 px-2 text-sm text-yellow-700 dark:text-yellow-300"
							>Maintenance</span
						>
					{:else if server.status === 'offline'}
						<span class="rounded-full bg-red-500/20 px-2 text-sm text-red-700 dark:text-red-300"
							>Offline</span
						>
					{/if}

					{#if status?.state === 'loading'}
						<span class="text-sm"
							><Icon icon="ph:circle-notch" class="inline animate-spin" /> Checking…</span
						>
					{:else if status?.state === 'online'}
						<span class="flex items-center gap-1 text-sm">
							<span class="size-2.5 rounded-full bg-green-500"></span>
							Online · {status.status.players}/{status.status.maxPlayers} players · {status.status
								.pingMs} ms{status.status.gameVersion
								? ` · Valheim ${status.status.gameVersion}`
								: ''}
						</span>
					{:else if status?.state === 'offline'}
						<span class="flex items-center gap-1 text-sm" title={status.error}>
							<span class="size-2.5 rounded-full bg-red-500"></span>
							Not answering
						</span>
					{/if}

					<div class="ml-auto flex gap-2">
						{#if server.address}
							<Button
								color="primary"
								icon="mdi:content-copy"
								onclick={() => copyAddress(server.address!)}
							>
								{server.address}
							</Button>
						{/if}
						{#if server.discord}
							<Link href={server.discord} class="flex items-center gap-1 self-center">
								<Icon icon="ic:baseline-discord" class="text-xl" /> Discord
							</Link>
						{/if}
					</div>
				</div>

				{#if server.notice}
					<div class="bg-accent-500/10 border-accent-500 mt-3 rounded-lg border-l-4 px-3 py-2">
						{server.notice}
					</div>
				{/if}

				<!-- the active profile against this server -->
				{#if server.modpack}
					<h3 class="text-primary-800 mt-4 mb-1 font-semibold dark:text-white">
						Your profile: {profiles.active?.name}
					</h3>

					{#if check === undefined}
						<p class="text-sm">Checking…</p>
					{:else if check === null}
						<p class="text-sm">Couldn't check this profile.</p>
					{:else}
						<div class="flex flex-col gap-1.5">
							{#if check.installedVersion === null}
								<p class="text-red-600 dark:text-red-400">
									<Icon icon="mdi:close-circle" class="mr-1 inline" />
									This profile doesn't have {server.modpack}. Install it from the Browse page or
									switch profiles.
								</p>
							{:else if !server.modpackVersion || check.installedVersion === server.modpackVersion}
								<p class="text-green-700 dark:text-green-400">
									<Icon icon="mdi:check-circle" class="mr-1 inline" />
									Modpack {check.installedVersion}{server.modpackVersion
										? ', the same version as the server'
										: ''}.
								</p>
							{:else}
								<div class="flex flex-wrap items-center gap-2">
									<p class="text-red-600 dark:text-red-400">
										<Icon icon="mdi:close-circle" class="mr-1 inline" />
										You have modpack {check.installedVersion}, the server runs {server.modpackVersion}.
									</p>
									{#if check.targetFound && packMods[i]}
										<Button
											icon="mdi:swap-vertical"
											loading={switching === i}
											onclick={() => switchVersion(i, server)}
										>
											Switch to {server.modpackVersion}
										</Button>
									{:else if !check.targetFound}
										<span class="text-sm">(that version isn't on Thunderstore or Hexium yet)</span>
									{/if}
								</div>
							{/if}

							{#if blocked.length > 0}
								<p class="text-red-600 dark:text-red-400">
									<Icon icon="mdi:cancel" class="mr-1 inline" />
									The server refuses {blocked.length === 1 ? 'this mod' : 'these mods'}; disable
									{blocked.length === 1 ? 'it' : 'them'} before joining:
									<b>{blocked.map((mod) => mod.name).join(', ')}</b>
								</p>
							{/if}
							{#if unlisted.length > 0}
								<p class="text-yellow-700 dark:text-yellow-400">
									<Icon icon="mdi:alert" class="mr-1 inline" />
									Not in the modpack and not on the server's allowed list, so the server may refuse
									{unlisted.length === 1 ? 'it' : 'them'}:
									<b>{unlisted.map((mod) => mod.name).join(', ')}</b>
								</p>
							{/if}
							{#if allowed.length > 0}
								<p class="text-sm">
									<Icon icon="mdi:check" class="mr-1 inline" />
									Extra mods the server allows: {allowed.map((mod) => mod.name).join(', ')}
								</p>
							{/if}
							{#if blocked.length === 0 && unlisted.length === 0 && check.installedVersion !== null}
								<p class="text-sm">No extra mods the server would refuse.</p>
							{/if}
						</div>
					{/if}
				{/if}

				{#if server.knownIssues && server.knownIssues.length > 0}
					<h3 class="text-primary-800 mt-4 mb-1 font-semibold dark:text-white">Known issues</h3>
					<ul class="flex flex-col gap-2">
						{#each server.knownIssues as issue}
							<li class="bg-primary-100 dark:bg-primary-800 rounded-lg px-3 py-2">
								<div class="text-primary-800 font-medium dark:text-white">{issue.title}</div>
								{#if issue.details}<div class="text-sm">{issue.details}</div>{/if}
								{#if issue.workaround}
									<div class="mt-1 text-sm">
										<span class="font-medium">Workaround:</span>
										{issue.workaround}
									</div>
								{/if}
							</li>
						{/each}
					</ul>
				{/if}

				{#if server.news && server.news.length > 0}
					<h3 class="text-primary-800 mt-4 mb-1 font-semibold dark:text-white">News</h3>
					<ul class="flex flex-col gap-2">
						{#each server.news as item}
							<li>
								<div class="text-primary-800 font-medium dark:text-white">
									{item.title}
									{#if item.date}<span class="text-primary-500 ml-2 text-sm font-normal"
											>{item.date}</span
										>{/if}
								</div>
								{#if item.body}<div class="text-sm whitespace-pre-line">{item.body}</div>{/if}
							</li>
						{/each}
					</ul>
				{/if}
			</section>
		{/each}
	{:else if !loading && feedSource.current === ''}
		<p class="text-primary-500 dark:text-primary-400 mt-8 text-center">
			No server feed yet. Paste the link from your server admins above.
		</p>
	{/if}
</div>

<ModpackRemovalsDialog />
