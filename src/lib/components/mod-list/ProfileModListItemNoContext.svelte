<script lang="ts">
	import type { AvailableUpdate, Mod, ProfileMod } from '../../types';
	import type { MouseEventHandler } from 'svelte/elements';
	import { formatModName, isNonReleaseVersion, modIconSrc } from '$lib/util';
	import Icon from '@iconify/svelte';
	import type { Snippet } from 'svelte';
	import type { ClassValue } from 'clsx';

	type Props = {
		mod: ProfileMod;
		index?: number;
		class?: ClassValue;
		selected?: boolean;
		onclick?: MouseEventHandler<HTMLDivElement>;
		leading?: Snippet;
		trailing?: Snippet;
		update?: AvailableUpdate;
		/** Modpack Edition: the main (first) modpack or one below it */
		packRole?: 'main' | 'sub';
	};

	let {
		mod,
		index = 0,
		class: classProp,
		selected,
		onclick,
		leading,
		trailing,
		update,
		packRole
	}: Props = $props();
</script>

<!-- svelte-ignore a11y_click_events_have_key_events -->
<div
	{onclick}
	role="button"
	tabindex="-1"
	class={[
		classProp,
		!mod.enabled && 'opacity-70',
		// can't use tailwind's odd: because the items are wrapped the virtual list item elements
		selected
			? 'dark:bg-primary-700 bg-primary-200'
			: index % 2 === 1 && 'dark:bg-primary-900/30 bg-primary-50',
		selected
			? 'dark:border-primary-500 border-primary-300'
			: 'dark:hover:bg-primary-700 hover:bg-primary-200 border-transparent',
		'group text-primary-600 dark:text-primary-300 mx-2 grid grid-cols-[auto_3fr_1fr_auto] items-center rounded-lg border p-2 lg:grid-cols-[auto_3fr_1fr_1fr_auto]'
	]}
>
	{#if leading}
		{@render leading()}
	{:else if packRole}
		<!-- Modpack Edition: which pack decides shared mods -->
		<div
			class={[
				'mr-2 flex h-12 w-5 rotate-180 items-center justify-center rounded-md text-[10px] leading-none font-semibold tracking-wider uppercase [writing-mode:vertical-rl]',
				packRole === 'main'
					? 'bg-accent-600 dark:bg-accent-700 text-white'
					: 'border-primary-400 text-primary-500 dark:border-primary-500 dark:text-primary-400 border'
			]}
			title={packRole === 'main'
				? 'Main modpack: where packs include the same mod, this pack decides its version.'
				: 'Sub modpack: the main modpack decides the version of mods both include. Drag this pack to the top to make it the main one.'}
		>
			{packRole === 'main' ? 'Main' : 'Sub'}
		</div>
	{:else}
		<div></div>
	{/if}

	<div class="flex items-center overflow-hidden">
		<img src={modIconSrc(mod.data)} alt={mod.data.name} class="mr-3 size-12 rounded-md" />

		<div class="mr-2 shrink overflow-hidden">
			<div
				class={[
					mod.enabled ? 'text-primary-800' : 'line-through',
					'font-medium',
					'flex items-center',
					'dark:text-white'
				]}
			>
				<span class="mr-2 truncate">{formatModName(mod.data.name)}</span>

				{#if mod.optional}
					<!-- Modpack Edition: the modpack marks this mod optional -->
					<span
						class="border-accent-600 text-accent-700 dark:border-accent-500 dark:text-accent-400 mr-2 shrink-0 rounded-full border px-1.5 text-xs leading-4 font-normal"
						title="Optional: your modpack includes this mod but doesn't require it. You can disable or remove it, and modpack updates and Resync won't put it back."
						>Optional</span
					>
				{/if}
				{#if mod.data.isPinned}
					<Icon class="text-primary-500 dark:text-primary-400 mr-1 shrink-0" icon="mdi:pin" />
				{/if}
				{#if mod.data.isDeprecated}
					<Icon class="mr-1 shrink-0 text-yellow-500" icon="mdi:warning" />
				{/if}
				{#if update}
					{#if isNonReleaseVersion(update.new)}
						<Icon class="text-accent-700 dark:text-accent-200 shrink-0" icon="mdi:flask-outline" />
					{:else}
						<Icon
							class="text-accent-600 dark:text-accent-500 shrink-0"
							icon="mdi:arrow-up-circle"
						/>
					{/if}
				{/if}
			</div>

			{#if mod.data.description}
				<div class="text-primary-500 dark:text-primary-400 truncate text-sm">
					{mod.data.description}
				</div>
			{/if}
		</div>
	</div>

	<div class="hidden overflow-hidden lg:block">
		{mod.data.author}
	</div>

	<div>
		{mod.data.version}
	</div>

	{#if trailing}
		{@render trailing()}
	{:else}
		<div></div>
	{/if}
</div>
