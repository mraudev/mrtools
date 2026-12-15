<script setup lang="ts">
import { computed } from "vue";
import { Monitor } from "@lucide/vue";
import EntryIcon from "./EntryIcon.vue";
import FileList from "./FileList.vue";
import ThisPC from "./ThisPC.vue";
import { drag } from "@/lib/dnd";
import { sortEntries } from "@/lib/fileTypes";
import { formatBytes, formatDate } from "@/lib/format";
import { activatePane, panes, type Side } from "@/lib/panes";
import { settings, state } from "@/lib/store";

const sides = computed<Side[]>(() => (panes.other ? ["left", "right"] : ["left"]));

/** Long folders are cut in the inactive pane – activating it shows everything. */
const MAX_ROWS = 1500;
const otherRows = computed(() => {
  const other = panes.other;
  if (!other) return [];
  const query = other.filter.trim().toLowerCase();
  const list = other.entries.filter(
    (e) => (settings.showHidden || !(e.hidden || e.system)) && (!query || e.name.toLowerCase().includes(query)),
  );
  return sortEntries(list, settings.sortKey, settings.ascending);
});
const otherSelected = computed(() => new Set(panes.other?.selected));

/** Activates the other pane; the entry under the pointer (if any) gets selected. */
function activate(event: PointerEvent) {
  if (event.button !== 0 && event.button !== 2) return;
  const row = (event.target as HTMLElement).closest<HTMLElement>("[data-path]");
  activatePane(row?.dataset.path);
}
</script>

<template>
  <div class="flex min-h-0 flex-1">
    <div
      v-for="side in sides"
      :key="side"
      class="flex min-w-0 flex-1 flex-col overflow-hidden"
      :class="side === 'right' && 'border-l border-border'"
    >
      <!-- Path above each pane, the active one marked. -->
      <div
        v-if="panes.other"
        class="flex h-6 shrink-0 items-center gap-1.5 border-b px-3 text-[11px]"
        :class="side === panes.active ? 'border-accent/50 bg-accent/10 text-foreground' : 'border-border text-muted-foreground'"
      >
        <span class="truncate font-mono" :title="side === panes.active ? state.path : panes.other.path">
          {{ (side === panes.active ? state.path : panes.other.path) || "Dieser PC" }}
        </span>
      </div>

      <template v-if="side === panes.active">
        <div v-if="state.path" class="min-h-0 flex-1"><FileList /></div>
        <ThisPC v-else />
      </template>

      <div
        v-else-if="panes.other"
        class="min-h-0 flex-1 cursor-default overflow-y-auto p-1.5 opacity-80"
        :data-drop="panes.other.path || undefined"
        :class="drag.op && drag.target === panes.other.path && 'ring-2 ring-accent/60 ring-inset'"
        title="Klicken oder Tab, um diesen Bereich zu bedienen"
        @pointerdown.capture="activate"
      >
        <div v-if="!panes.other.path" class="flex h-full flex-col items-center justify-center gap-2 text-xs text-muted-foreground">
          <Monitor class="size-8" :stroke-width="1.25" />
          Dieser PC
        </div>
        <div
          v-for="entry in otherRows.slice(0, MAX_ROWS)"
          :key="entry.path"
          :data-path="entry.path"
          :data-drop="entry.isDir ? entry.path : undefined"
          class="grid h-7 grid-cols-[minmax(120px,1fr)_140px_90px] items-center rounded-md border text-[13px]"
          :class="[
            otherSelected.has(entry.path) ? 'border-accent/20 bg-accent/10' : 'border-transparent',
            entry.hidden && 'opacity-50',
            drag.op && drag.target === entry.path && '!border-accent !bg-accent/25',
          ]"
        >
          <div class="flex min-w-0 items-center gap-2 px-2">
            <EntryIcon :entry="entry" class="size-4" />
            <span class="truncate">{{ entry.name }}</span>
          </div>
          <div class="truncate px-2 text-xs text-muted-foreground tabular-nums">{{ formatDate(entry.modified) }}</div>
          <div class="truncate pr-3 text-right text-xs text-muted-foreground tabular-nums">
            {{ entry.isDir ? "" : formatBytes(entry.size) }}
          </div>
        </div>
        <p v-if="otherRows.length > MAX_ROWS" class="p-2 text-center text-xs text-muted-foreground">
          … und {{ otherRows.length - MAX_ROWS }} weitere
        </p>
      </div>
    </div>
  </div>
</template>
