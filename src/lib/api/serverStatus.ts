// Modpack Edition: the Server page's backend calls.
import { invoke } from '$lib/invoke';
import type { Backend } from '$lib/types';

/** The `server` object from a modpack's manifest.json. */
export type ServerInfo = {
	name: string | null;
	/** `host:port`, the address players join with (game port, default 2456). */
	address: string | null;
	discord: string | null;
	allowedClientMods: string[];
	blockedClientMods: string[];
};

/** A modpack in the active profile, with the server it names, if any. */
export type PackServer = {
	name: string;
	/** `Owner-Name` */
	fullName: string;
	packageUuid: string;
	backend: Backend;
	installedVersion: string;
	installedVersionUuid: string;
	latestVersion: string;
	latestVersionUuid: string;
	server: ServerInfo | null;
};

export type ServerStatus = {
	name: string;
	players: number;
	maxPlayers: number;
	version: string;
	keywords: string | null;
	/** The Valheim version the server runs. */
	gameVersion: string | null;
	pingMs: number;
	/** Null if the server doesn't answer the player query. Valheim leaves names blank. */
	playerList: { name: string; onlineSecs: number }[] | null;
};

export type ExtraMod = {
	name: string;
	fullName: string;
	status: 'allowed' | 'blocked' | 'unlisted';
};

export type Compat = {
	installedVersion: string | null;
	targetFound: boolean;
	extraMods: ExtraMod[];
	/** The installed pack's mods off the version it pins (installed null: missing). */
	offPin: OffPin[];
	/** Mods a higher-priority modpack in the profile pins at another version. */
	overridden: Overridden[];
};

export type Overridden = {
	name: string;
	pinned: string;
	used: string;
	/** The pack whose version is used. */
	by: string;
};

export type OffPin = {
	name: string;
	installed: string | null;
	pinned: string;
};

export const getPackServers = () => invoke<PackServer[]>('get_pack_servers');

export const queryStatus = (address: string) =>
	invoke<ServerStatus>('query_server_status', { address });

/** Enabled mods the pack doesn't include, against the server's client-mod rules. */
export const checkCompat = (pack: PackServer) =>
	invoke<Compat>('check_server_compat', {
		args: {
			modpack: pack.fullName,
			modpackVersion: pack.latestVersion,
			allowed: pack.server?.allowedClientMods ?? [],
			blocked: pack.server?.blockedClientMods ?? []
		}
	});
