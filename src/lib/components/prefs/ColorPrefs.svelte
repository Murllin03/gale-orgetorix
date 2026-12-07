<script lang="ts">
	import { m } from '$lib/paraglide/messages';
	import { primaryColorSetting, accentColorSetting } from '$lib/state/theme.svelte';
	import ColorPref from './ColorPref.svelte';
</script>

<ColorPref
	label={m.colorPref_title_primary()}
	setting={primaryColorSetting}
	initialCustomColor="#5c5550">{m.prefs_appearance_color_primary_content()}</ColorPref
>
<ColorPref
	label={m.colorPref_title_accent()}
	setting={accentColorSetting}
	initialCustomColor="#b4552d">{m.prefs_appearance_color_accent_content()}</ColorPref
>
