<script lang="ts">
	// Modpack Edition: shown when a modpack update drops mods (see modpackRemovals).
	import Button from '$lib/components/ui/Button.svelte';
	import Checklist from '$lib/components/ui/Checklist.svelte';
	import ConfirmDialog from '$lib/components/ui/ConfirmDialog.svelte';
	import modpackRemovals from '$lib/state/modpackRemovals.svelte';
	import type { DroppedMod } from '$lib/types';
</script>

<ConfirmDialog
	title="The modpack no longer includes these mods"
	bind:open={modpackRemovals.open}
	onCancel={modpackRemovals.cancel}
>
	The new version of the modpack removed these mods. Remove them from your profile too, so you match
	what the server expects? Their config files are kept.

	<Checklist
		class="mt-3"
		title="Remove"
		maxHeight="sm"
		items={modpackRemovals.mods}
		get={(mod: DroppedMod) => modpackRemovals.selected.includes(mod.uuid)}
		set={(mod: DroppedMod, _, value) => {
			const others = modpackRemovals.selected.filter((uuid) => uuid !== mod.uuid);
			modpackRemovals.selected = value ? [...others, mod.uuid] : others;
		}}
		setAll={(value) =>
			(modpackRemovals.selected = value ? modpackRemovals.mods.map((mod) => mod.uuid) : [])}
		getLabel={(mod: DroppedMod) => `${mod.name} ${mod.version}`}
	/>

	{#snippet buttons()}
		<Button color="primary" onclick={modpackRemovals.keepAll}>Update, keep all</Button>
		<Button color="accent" onclick={modpackRemovals.removeSelected}>
			Update and remove {modpackRemovals.selected.length}
		</Button>
	{/snippet}
</ConfirmDialog>
