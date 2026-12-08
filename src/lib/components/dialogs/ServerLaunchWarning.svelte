<script lang="ts">
	// Orgetorix build: shown before launching when a modpack in the profile is
	// outdated, or has mods its server refuses (see orgetorixServer.launchProblems).
	import Button from '$lib/components/ui/Button.svelte';
	import Dialog from '$lib/components/ui/Dialog.svelte';
	import { describeOffPin, launchWarning } from '$lib/state/orgetorixServer.svelte';
	import Icon from '@iconify/svelte';
</script>

<Dialog
	title="This profile may not get into the server"
	bind:open={launchWarning.open}
	onclose={launchWarning.cancel}
>
	<div class="text-primary-600 dark:text-primary-300 flex flex-col gap-3">
		{#each launchWarning.problems as problem (problem.pack.fullName)}
			<div>
				<div class="text-primary-800 font-semibold dark:text-white">
					{problem.pack.server?.name ?? problem.pack.name}
				</div>

				{#if problem.outdated}
					<div class="mt-1 flex flex-wrap items-center gap-2">
						<span class="text-red-600 dark:text-red-400">
							<Icon icon="mdi:close-circle" class="mr-1 inline" />
							You have {problem.pack.name}
							{problem.pack.installedVersion}; the newest is {problem.pack.latestVersion}.
						</span>
						<Button
							icon="mdi:arrow-up-circle"
							loading={launchWarning.busy}
							onclick={() => launchWarning.update(problem.pack)}
						>
							Update to {problem.pack.latestVersion}
						</Button>
					</div>
				{/if}

				{#if problem.offPin.length > 0 && !problem.outdated}
					<div class="mt-1 flex flex-wrap items-center gap-2">
						<span class="text-red-600 dark:text-red-400">
							<Icon icon="mdi:close-circle" class="mr-1 inline" />
							{problem.offPin.length === 1 ? "A mod isn't" : `${problem.offPin.length} mods aren't`}
							at the version the modpack uses:
							<b>{problem.offPin.map(describeOffPin).join(', ')}</b>
						</span>
						<Button
							icon="mdi:sync"
							loading={launchWarning.busy}
							onclick={() => launchWarning.resync(problem.pack)}
						>
							Resync
						</Button>
					</div>
				{/if}

				{#if problem.blocked.length > 0}
					<p class="mt-1 text-red-600 dark:text-red-400">
						<Icon icon="mdi:cancel" class="mr-1 inline" />
						The server refuses: <b>{problem.blocked.join(', ')}</b>. Disable
						{problem.blocked.length === 1 ? 'it' : 'them'} before joining.
					</p>
				{/if}

				{#if problem.unlisted.length > 0}
					<p class="mt-1 text-yellow-700 dark:text-yellow-400">
						<Icon icon="mdi:alert" class="mr-1 inline" />
						Not in the modpack or on the server's allowed list:
						<b>{problem.unlisted.join(', ')}</b>. The server may refuse
						{problem.unlisted.length === 1 ? 'it' : 'them'}.
					</p>
				{/if}
			</div>
		{/each}
	</div>

	<div class="mt-4 flex justify-end gap-2">
		<Button color="primary" onclick={launchWarning.cancel}>Cancel</Button>
		<Button color="primary" icon="mdi:play-circle" onclick={launchWarning.launchAnyway}>
			Launch anyway
		</Button>
	</div>
</Dialog>
