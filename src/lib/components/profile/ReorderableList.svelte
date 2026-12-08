<script lang="ts">
	import { DragDropProvider, DragOverlay } from '@dnd-kit/svelte';
	import { isSortable } from '@dnd-kit/svelte/sortable';
	import { PointerActivationConstraints, PointerSensor } from '@dnd-kit/dom';
	import ReorderableMod from './ReorderableMod.svelte';
	import type { ListItem, ProfileMod } from '$lib/types';
	import type { Snippet } from 'svelte';
	import VirtualList from '../ui/VirtualList.svelte';
	import ProfileModListItemNoContext from '../mod-list/ProfileModListItemNoContext.svelte';

	type Props = {
		items: ListItem[];
		mod: Snippet<[{ mod: ProfileMod; index: number }]>;
		onmove?: (item: ListItem, fromIndex: number, toIndex: number) => void;
		reorderable?: boolean;
		/** Modpack Edition: CSS height of the list (default fills the parent). */
		height?: string;
		/** Modpack Edition: items that can't be dragged (they stay where they are). */
		fixed?: (mod: ProfileMod) => boolean;
	};

	let { items = $bindable(), mod, onmove, reorderable = true, height, fixed }: Props = $props();

	let hovering: ListItem | null = $state(null);

	function itemId(item: ListItem) {
		return item.type === 'folder' ? item.folder.id : item.mod.data.uuid;
	}

	function onDragOver(event: any) {
		const { source, target } = event.operation;

		if (!isSortable(source) || !isSortable(target) || source.id === target.id) {
			return;
		}

		const fromIndex = items.findIndex((item) => itemId(item) === source.id);
		const toIndex = items.findIndex((item) => itemId(item) === target.id);

		if (fromIndex === -1 || toIndex === -1) {
			return;
		}

		// Modpack Edition: nothing passes a fixed item (the modpack stays on top)
		const targetItem = items[toIndex];
		if (fixed && targetItem.type === 'mod' && fixed(targetItem.mod)) {
			return;
		}

		const newItems = [...items];
		const [removed] = newItems.splice(fromIndex, 1);
		newItems.splice(toIndex, 0, removed);
		items = newItems;

		onmove?.(removed, fromIndex, toIndex);
	}
</script>

<DragDropProvider
	{onDragOver}
	sensors={(defaults) => [
		...defaults.filter((sensor) => sensor !== PointerSensor),
		PointerSensor.configure({
			activationConstraints: [new PointerActivationConstraints.Distance({ value: 6 })]
		})
	]}
>
	<VirtualList {items} {height} rowId={(item) => itemId(item)} itemHeight={58}>
		{#snippet children({ item, index })}
			{@const hovered = item === hovering}

			{#if item.type === 'folder'}
				<!-- <ReorderableFolder folder={item.folder} {index} {hovered} /> -->
			{:else}
				<ReorderableMod
					mod={item.mod}
					{index}
					{hovered}
					disabled={!reorderable || (fixed?.(item.mod) ?? false)}
				>
					{@render mod({ mod: item.mod, index })}
				</ReorderableMod>
			{/if}
		{/snippet}
	</VirtualList>

	<DragOverlay dropAnimation={{ duration: 150, easing: 'cubic-bezier(0.33, 1, 0.68, 1)' }}>
		{#snippet children(source)}
			<ProfileModListItemNoContext mod={source.data.mod} />
		{/snippet}
	</DragOverlay>
</DragDropProvider>
