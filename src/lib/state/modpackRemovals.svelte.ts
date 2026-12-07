// Orgetorix build: asks which mods to remove when a modpack update drops them.
// The dialog itself is ModpackRemovalsDialog, mounted once on the mods page.

import * as api from '$lib/api';
import { pushInfoToast } from '$lib/toast';
import type { DroppedMod, ModId } from '$lib/types';

class ModpackRemovals {
	open = $state(false);
	mods: DroppedMod[] = $state([]);
	selected: string[] = $state([]);

	#resolve: ((remove: string[] | null) => void) | null = null;

	/** Resolves with the mods to remove, or null if the update was cancelled. */
	ask(mods: DroppedMod[]): Promise<string[] | null> {
		this.#finish(null);
		this.mods = mods;
		this.selected = mods.map((mod) => mod.uuid);
		this.open = true;
		return new Promise((resolve) => (this.#resolve = resolve));
	}

	removeSelected = () => this.#finish(this.selected);
	keepAll = () => this.#finish([]);
	cancel = () => this.#finish(null);

	#finish(remove: string[] | null) {
		// resolve first: closing the dialog also calls cancel
		const resolve = this.#resolve;
		this.#resolve = null;
		resolve?.(remove);
		this.open = false;
	}
}

const modpackRemovals = new ModpackRemovals();
export default modpackRemovals;

async function confirm(dropped: DroppedMod[]): Promise<string[] | null> {
	return dropped.length === 0 ? [] : await modpackRemovals.ask(dropped);
}

function toast(removed: number) {
	if (removed === 0) return;
	pushInfoToast({
		message: `Removed ${removed} mod${removed === 1 ? '' : 's'} the modpack no longer includes.`
	});
}

/** Updates mods, first asking about mods an updated modpack drops. False if cancelled. */
export async function updateMods(packageUuids: string[], respectIgnored: boolean) {
	const remove = await confirm(
		await api.profile.update.droppedByUpdate(packageUuids, respectIgnored)
	);
	if (remove === null) return false;

	await api.profile.update.mods(packageUuids, respectIgnored, remove);
	toast(remove.length);
	return true;
}

/** Changes a mod's version, first asking about mods a modpack drops. False if cancelled. */
export async function changeModVersion(id: ModId) {
	const remove = await confirm(await api.profile.update.droppedByVersionChange(id));
	if (remove === null) return false;

	await api.profile.update.changeModVersion(id, remove);
	toast(remove.length);
	return true;
}
