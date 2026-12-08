// Orgetorix build: server checks, shared by the Server page and the
// pre-launch warning. Everything comes from the profile's modpacks: their
// newest version is the one to be on, and the `server` details in their
// manifest add the client-mod rules.

import * as api from '$lib/api';
import type { Compat, PackServer } from '$lib/api/orgetorixServer';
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

export type LaunchProblem = {
	pack: PackServer;
	outdated: boolean;
	blocked: string[];
	unlisted: string[];
};

function problemsOf(pack: PackServer, compat: Compat | null): LaunchProblem | null {
	const blocked =
		compat?.extraMods.filter((mod) => mod.status === 'blocked').map((mod) => mod.name) ?? [];
	const unlisted =
		compat?.extraMods.filter((mod) => mod.status === 'unlisted').map((mod) => mod.name) ?? [];
	const outdated = isOutdated(pack);

	return outdated || blocked.length > 0 || unlisted.length > 0
		? { pack, outdated, blocked, unlisted }
		: null;
}

/** What would stop the active profile joining its modpacks' servers: an
 * outdated pack, and (for packs that name a server) mods it would refuse. */
export async function launchProblems(): Promise<LaunchProblem[]> {
	try {
		const packs = await api.orgetorixServer.getPackServers();
		const problems: LaunchProblem[] = [];

		for (const pack of packs) {
			const compat = pack.server ? await api.orgetorixServer.checkCompat(pack) : null;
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
	update = async (pack: PackServer) => {
		// step aside while the version change may ask about dropped mods
		this.busy = true;
		this.open = false;
		try {
			if (!(await updatePack(pack))) return;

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
