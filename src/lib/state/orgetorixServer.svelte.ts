// Orgetorix build: the server feed, shared by the Server page and the
// pre-launch check.

import * as api from '$lib/api';
import type { Compat, FeedServer, ServerFeed } from '$lib/api/orgetorixServer';
import { PersistedState } from '$lib/state/persisted-state.svelte';
import * as modpackUpdates from '$lib/state/modpackRemovals.svelte';
import type { ProfileMod, QueryModsArgs } from '$lib/types';

export const feedSource = new PersistedState('orgetorixServerFeed', '');

export async function fetchFeed(): Promise<ServerFeed | null> {
	const source = feedSource.current.trim();
	if (source === '') return null;

	const feed = await api.orgetorixServer.fetchFeed(source);
	if (!Array.isArray(feed?.servers)) {
		throw 'The feed has no "servers" list.';
	}
	return feed;
}

const ALL_MODS: QueryModsArgs = {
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
};

async function findPackMod(server: FeedServer): Promise<ProfileMod | null> {
	if (!server.modpack) return null;

	const wanted = server.modpack.trim().toLowerCase();
	const result = await api.profile.query(ALL_MODS);
	return (
		result.mods.find((mod) => `${mod.data.author}-${mod.data.name}`.toLowerCase() === wanted) ??
		null
	);
}

/** Changes the active profile's modpack to the server's version. False if
 * it couldn't, or the user cancelled. */
export async function switchToServerVersion(server: FeedServer): Promise<boolean> {
	const pack = await findPackMod(server);
	const version = pack?.data.versions.find((v) => v.name === server.modpackVersion);
	if (!pack || !version) return false;

	return await modpackUpdates.changeModVersion({
		packageUuid: pack.data.uuid,
		versionUuid: version.uuid,
		backend: pack.data.backend
	});
}

export function versionMismatch(server: FeedServer, compat: Compat) {
	return (
		compat.installedVersion !== null &&
		!!server.modpackVersion &&
		compat.installedVersion !== server.modpackVersion
	);
}

export type LaunchProblem = {
	server: FeedServer;
	compat: Compat;
	mismatch: boolean;
	blocked: string[];
	unlisted: string[];
};

/** What would stop the active profile joining the feed's servers: only
 * servers whose modpack the profile has are checked. Empty when there's no
 * feed, or it can't be read in time. */
export async function launchProblems(timeoutMs = 5000): Promise<LaunchProblem[]> {
	const check = async () => {
		const feed = await fetchFeed();
		if (!feed) return [];

		const problems: LaunchProblem[] = [];
		for (const server of feed.servers) {
			if (!server.modpack) continue;

			const compat = await api.orgetorixServer.checkCompat(server);
			if (compat.installedVersion === null) continue; // not a profile for this server

			const blocked = compat.extraMods.filter((m) => m.status === 'blocked').map((m) => m.name);
			const unlisted = compat.extraMods.filter((m) => m.status === 'unlisted').map((m) => m.name);
			const mismatch = versionMismatch(server, compat);

			if (mismatch || blocked.length > 0 || unlisted.length > 0) {
				problems.push({ server, compat, mismatch, blocked, unlisted });
			}
		}
		return problems;
	};

	const timeout = new Promise<LaunchProblem[]>((resolve) =>
		setTimeout(() => resolve([]), timeoutMs)
	);

	try {
		return await Promise.race([check(), timeout]);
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

	/** Switches the modpack to a server's version, then launches if nothing
	 * else is wrong. */
	switchVersion = async (server: FeedServer) => {
		// step aside while the version change may ask about dropped mods
		this.busy = true;
		this.open = false;
		try {
			if (!(await switchToServerVersion(server))) return;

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
