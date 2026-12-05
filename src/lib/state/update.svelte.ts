import { isFlatpak } from '$lib/api';
import { check, type Update } from '@tauri-apps/plugin-updater';

class UpdateState {
	next: Update | null = $state(null);
	isChecking = $state(false);

	refresh = async () => {
		if (this.isChecking) return;

		// Orgetorix build: updates come from this fork's GitHub releases
		// (endpoint and key in tauri.conf.json), not from official Gale.
		this.isChecking = true;
		this.next = await check();
		this.isChecking = false;
	};
}

const updates = new UpdateState();
export default updates;
