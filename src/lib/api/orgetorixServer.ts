// Orgetorix build: the Server page's backend calls.
import { invoke } from '$lib/invoke';

export type FeedIssue = {
	title: string;
	details?: string;
	workaround?: string;
};

export type FeedNews = {
	date?: string;
	title: string;
	body?: string;
};

export type FeedServer = {
	name: string;
	/** `host:port`, the address players join with (game port, default 2456). */
	address?: string;
	/** `Owner-Name` of the server's modpack. */
	modpack?: string;
	modpackVersion?: string;
	/** Admin-set state shown next to the live status. */
	status?: 'online' | 'maintenance' | 'offline';
	notice?: string;
	discord?: string;
	knownIssues?: FeedIssue[];
	news?: FeedNews[];
	clientMods?: {
		allowed?: string[];
		blocked?: string[];
	};
};

export type ServerFeed = {
	servers: FeedServer[];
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
};

export const fetchFeed = (source: string) => invoke<ServerFeed>('fetch_server_feed', { source });

export const queryStatus = (address: string) =>
	invoke<ServerStatus>('query_server_status', { address });

export const checkCompat = (server: FeedServer) =>
	invoke<Compat>('check_server_compat', {
		args: {
			modpack: server.modpack ?? '',
			modpackVersion: server.modpackVersion ?? null,
			allowed: server.clientMods?.allowed ?? [],
			blocked: server.clientMods?.blocked ?? []
		}
	});
