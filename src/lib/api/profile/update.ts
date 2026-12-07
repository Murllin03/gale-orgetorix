import { invoke } from '$lib/invoke';
import type { DroppedMod, ModId } from '$lib/types';

export const resyncModpack = (packageUuid: string) =>
	invoke<number>('resync_modpack', { uuid: packageUuid });
// `remove`: mods to remove once the update has finished because the modpack
// being updated no longer includes them (from the droppedBy... calls below).
export const changeModVersion = (id: ModId, remove: string[] = []) =>
	invoke('change_mod_version', { id, remove });
export const mods = (packageUuids: string[], respectIgnored: boolean, remove: string[] = []) =>
	invoke('update_mods', { uuids: packageUuids, respectIgnored, remove });
export const droppedByVersionChange = (id: ModId) =>
	invoke<DroppedMod[]>('modpack_dropped_by_version_change', { id });
export const droppedByUpdate = (packageUuids: string[], respectIgnored: boolean) =>
	invoke<DroppedMod[]>('modpack_dropped_by_update', { uuids: packageUuids, respectIgnored });
export const ignore = (versionUuid: string) => invoke('ignore_update', { versionUuid });
export const ignorePackage = (packageUuid: string) =>
	invoke('ignore_package_updates', { packageUuid });
export const resume = (id: ModId) => invoke('resume_updates', { id });
