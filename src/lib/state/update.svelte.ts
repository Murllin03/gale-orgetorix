import { isFlatpak } from '$lib/api';
import { check, type Update } from '@tauri-apps/plugin-updater';

class UpdateState {
	next: Update | null = $state(null);
	isChecking = $state(false);

	refresh = async () => {
		if (this.isChecking) return;

		// Patched build: self-updating is disabled, because the official
		// update would replace this build and drop the dependency-upgrade patch.
		// Run rebuild-gale.ps1 to move to a new Gale release instead.
		void check;
		this.next = null;
	};
}

const updates = new UpdateState();
export default updates;
