// Orgetorix build: server checks, shared by the Server page and the
// pre-launch warning. Everything comes from the profile's modpacks: their
// newest version is the one to be on, and the `server` details in their
// manifest add the client-mod rules.

import * as api from '$lib/api';
import type { Compat, OffPin, PackServer } from '$lib/api/orgetorixServer';
import * as modpackUpdates from '$lib/state/modpackRemovals.svelte';

export const isOutdated = (pack: PackServer) => pack.installedVersion !== pack.latestVersion;

/** Changes a modpack to its newest version. False if cancelled. */
export function updatePack(pack: PackServer): Promise<boolean> {
	return modpackUpdates.changeModVersion({
		packageUuid: pack.packageUuid,
		versionUuid: pack.latestVersionUuid,
		backend: pack.backend
	});
}

/** Sets every mod to the version the installed pack pins. */
export async function resyncPack(pack: PackServer): Promise<number> {
	return await api.profile.update.resyncModpack(pack.packageUuid);
}

export function describeOffPin(mod: OffPin) {
	return mod.installed === null
		? `${mod.name} (missing)`
		: `${mod.name} ${mod.installed} → ${mod.pinned}`;
}

export type LaunchProblem = {
	pack: PackServer;
	outdated: boolean;
	offPin: OffPin[];
	blocked: string[];
	unlisted: string[];
};

function problemsOf(pack: PackServer, compat: Compat | null): LaunchProblem | null {
	// the client-mod rules only apply to packs that name their server
	const extras = pack.server ? (compat?.extraMods ?? []) : [];
	const blocked = extras.filter((mod) => mod.status === 'blocked').map((mod) => mod.name);
	const unlisted = extras.filter((mod) => mod.status === 'unlisted').map((mod) => mod.name);
	const offPin = compat?.offPin ?? [];
	const outdated = isOutdated(pack);

	return outdated || offPin.length > 0 || blocked.length > 0 || unlisted.length > 0
		? { pack, outdated, offPin, blocked, unlisted }
		: null;
}

/** What would stop the active profile joining its modpacks' servers: an
 * outdated pack, and (for packs that name a server) mods it would refuse. */
export async function launchProblems(): Promise<LaunchProblem[]> {
	try {
		const packs = await api.orgetorixServer.getPackServers();
		const problems: LaunchProblem[] = [];

		for (const pack of packs) {
			const compat = await api.orgetorixServer.checkCompat(pack).catch(() => null);
			const problem = problemsOf(pack, compat);
			if (problem) problems.push(problem);
		}

		return problems;
	} catch {
		return [];
	}
}

/** The pre-launch warning: asks whether to launch despite the problems. */
class LaunchWarning {
	open = $state(false);
	problems: LaunchProblem[] = $state([]);
	busy = $state(false);

	#resolve: ((launch: boolean) => void) | null = null;

	/** Resolves true to launch, false to cancel. */
	ask(problems: LaunchProblem[]): Promise<boolean> {
		this.#finish(false);
		this.problems = problems;
		this.open = true;
		return new Promise((resolve) => (this.#resolve = resolve));
	}

	launchAnyway = () => this.#finish(true);
	cancel = () => this.#finish(false);

	/** Updates a modpack, then launches if nothing else is wrong. */
	update = (pack: PackServer) => this.#fix(() => updatePack(pack));

	/** Resyncs a modpack, then launches if nothing else is wrong. */
	resync = (pack: PackServer) => this.#fix(async () => (await resyncPack(pack), true));

	#fix = async (action: () => Promise<boolean>) => {
		// step aside while a version change may ask about dropped mods
		this.busy = true;
		this.open = false;
		try {
			if (!(await action())) return;

			const left = await launchProblems();
			if (left.length === 0) {
				this.#finish(true);
			} else {
				this.problems = left;
			}
		} finally {
			this.busy = false;
			if (this.#resolve) this.open = true;
		}
	};

	#finish(launch: boolean) {
		const resolve = this.#resolve;
		this.#resolve = null;
		resolve?.(launch);
		this.open = false;
	}
}

export const launchWarning = new LaunchWarning();
