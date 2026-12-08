<script lang="ts">
	// Orgetorix build: the mods the profile's modpacks mark optional, kept
	// apart from the required ones. Installed optional mods can be toggled and
	// removed like any other; the ones the user doesn't have stay listed with
	// an Add button, so it's always clear what the pack offers.
	import type { AvailableUpdate, ModContextItem, OptionalMod, ProfileMod } from '$lib/types';
	import Icon from '@iconify/svelte';
	import ProfileModListItem from './ProfileModListItem.svelte';
	import ProfileModListItemNoContext from './ProfileModListItemNoContext.svelte';
	import Button from '$lib/components/ui/Button.svelte';
	import { PersistedState } from '$lib/state/persisted-state.svelte';

	type Props = {
		installed: ProfileMod[];
		available: OptionalMod[];
		locked: boolean;
		contextItems: ModContextItem<ProfileMod>[];
		updates: Map<string, AvailableUpdate>;
		selectedUuid: string | null;
		ontoggle: (mod: ProfileMod, newState: boolean) => void;
		onselect: (mod: ProfileMod) => void;
		onadd: (mod: OptionalMod) => Promise<void>;
	};

	let {
		installed,
		available,
		locked,
		contextItems,
		updates,
		selectedUuid,
		ontoggle,
		onselect,
		onadd
	}: Props = $props();

	const expanded = new PersistedState('optionalModsExpanded', true);

	let adding: Set<string> = $state(new Set());

	let total = $derived(installed.length + available.length);

	async function add(mod: OptionalMod) {
		adding = new Set(adding).add(mod.data.uuid);
		try {
			await onadd(mod);
		} finally {
			const next = new Set(adding);
			next.delete(mod.data.uuid);
			adding = next;
		}
	}

	function asProfileMod(mod: OptionalMod): ProfileMod {
		return {
			enabled: true,
			configFile: null,
			alternateBackend: null,
			optional: false,
			data: mod.data
		};
	}
</script>

{#if total > 0}
	<div
		class="border-primary-300 dark:border-primary-700 mt-2 mb-2 flex shrink-0 flex-col overflow-hidden rounded-lg border {expanded.current
			? 'max-h-[40%]'
			: ''}"
	>
		<button
			class="bg-primary-100 dark:bg-primary-800 hover:bg-primary-200 dark:hover:bg-primary-700 text-primary-800 flex w-full shrink-0 items-center gap-2 px-3 py-2 text-left dark:text-white"
			onclick={() => (expanded.current = !expanded.current)}
		>
			<Icon
				icon={expanded.current ? 'mdi:chevron-down' : 'mdi:chevron-right'}
				class="shrink-0 text-lg"
			/>
			<span class="font-semibold">Optional mods</span>
			<span class="text-primary-500 dark:text-primary-400 text-sm">
				{installed.length} of {total} installed
			</span>
			<span class="text-primary-500 dark:text-primary-400 ml-auto hidden truncate text-xs md:block">
				Your modpack offers these but doesn't require them. Add or remove them any time.
			</span>
		</button>

		{#if expanded.current}
			<div class="overflow-y-auto py-1">
				{#each installed as mod, index (mod.data.uuid)}
					<ProfileModListItem
						{mod}
						{index}
						{locked}
						{contextItems}
						update={updates.get(mod.data.uuid)}
						selected={selectedUuid === mod.data.uuid}
						ontoggle={(newState) => ontoggle(mod, newState)}
						onclick={() => onselect(mod)}
					/>
				{/each}

				{#each available as mod, i (mod.data.uuid)}
					<ProfileModListItemNoContext
						mod={asProfileMod(mod)}
						index={installed.length + i}
						class="cursor-default opacity-60 hover:opacity-100"
					>
						{#snippet trailing()}
							<Button
								color="accent"
								icon="mdi:plus"
								class="mr-1"
								disabled={locked}
								loading={adding.has(mod.data.uuid)}
								onclick={() => add(mod)}
								title="Install the version {mod.packName} uses"
							>
								Add
							</Button>
						{/snippet}
					</ProfileModListItemNoContext>
				{/each}
			</div>
		{/if}
	</div>
{/if}
