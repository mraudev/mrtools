<script setup lang="ts">
import { computed, nextTick, onMounted, onUnmounted, ref, watch } from "vue";
import {
  ContextMenuRoot,
  ContextMenuTrigger,
  DropdownMenuCheckboxItem,
  DropdownMenuContent,
  DropdownMenuItemIndicator,
  DropdownMenuLabel,
  DropdownMenuPortal,
  DropdownMenuRoot,
  DropdownMenuTrigger,
} from "reka-ui";
import { ArrowDown, ArrowUp, Check, Columns3, FolderOpen, LoaderCircle, SearchX } from "@lucide/vue";
import EntryIcon from "./EntryIcon.vue";
import EntryMenu from "./EntryMenu.vue";
import RenameInput from "./RenameInput.vue";
import { openEntry, openSelection } from "@/lib/actions";
import { beginDrag, drag } from "@/lib/dnd";
import { kindOf, typeLabel } from "@/lib/fileTypes";
import { formatBytes, formatDate } from "@/lib/format";
import { gitStatus, nameColor } from "@/lib/git";
import { formatDuration, media, mediaKey, requestMedia } from "@/lib/media";
import { openOnMiddleClick } from "@/lib/tabs";
import { selectOnly, selectRange, settings, sortBy, state, toggleSelected, visible } from "@/lib/store";
import type { Entry, OptionalColumn, SortKey } from "@/lib/types";

const ROW_HEIGHT = 28;
const TILE_WIDTH = 116;
const TILE_HEIGHT = 112;
const PADDING = 6;

const scroller = ref<HTMLElement>();
const scrollTop = ref(0);
const viewWidth = ref(0);
const viewHeight = ref(0);

/** Columns that can be switched on, shown after the size. */
const OPTIONAL: { key: OptionalColumn; label: string; width: string; class: string }[] = [
  { key: "created", label: "Erstellt", width: "150px", class: "" },
  { key: "attributes", label: "Attribute", width: "80px", class: "" },
  { key: "dimensions", label: "Abmessungen", width: "110px", class: "justify-end pr-3" },
  { key: "duration", label: "Länge", width: "72px", class: "justify-end pr-3" },
];
const extraColumns = computed(() => OPTIONAL.filter((c) => settings.columns.includes(c.key)));
/** Lists too narrow for all columns (two panes, small window, extra columns) leave out the type – the
 *  icon tells it too – and use narrower columns. What still does not fit is cut off on the right. */
const compact = computed(() => {
  const extra = extraColumns.value.reduce((sum, c) => sum + parseInt(c.width), 0);
  return viewWidth.value > 0 && viewWidth.value < 200 + 150 + 140 + 96 + 28 + extra + 16;
});
/** The last column holds the column chooser in the header. */
const gridColumns = computed(() => ({
  gridTemplateColumns: [
    compact.value ? "minmax(120px,1fr) 122px 80px" : "minmax(200px,1fr) 150px 140px 96px",
    ...extraColumns.value.map((c) => c.width),
    "28px",
  ]
    .filter(Boolean)
    .join(" "),
}));

function toggleColumn(key: OptionalColumn, on: boolean) {
  const keep = settings.columns.filter((c) => c !== key);
  // Kept in the order of OPTIONAL.
  settings.columns = OPTIONAL.map((c) => c.key).filter((c) => keep.includes(c) || (on && c === key));
}

/** R(eadonly), H(idden), S(ystem), L(ink) – like Explorer's attribute column. */
const attributeLetters = (e: Entry) =>
  [e.readonly && "R", e.hidden && "H", e.system && "S", e.link && "L"].filter(Boolean).join(" ");

const MEDIA_KINDS = new Set(["image", "video", "audio"]);
const hasMedia = (e: Entry) => !e.isDir && MEDIA_KINDS.has(kindOf(e));
const mediaOf = (e: Entry) => (hasMedia(e) ? media.get(mediaKey(e)) : undefined);
function dimensions(e: Entry) {
  const m = mediaOf(e);
  return m?.width ? `${m.width} × ${m.height}` : "";
}
function duration(e: Entry) {
  const m = mediaOf(e);
  return m?.durationMs ? formatDuration(m.durationMs) : "";
}

/** Start of Shift ranges. */
const anchor = ref("");
const menuOnEntry = ref(false);

const grid = computed(() => settings.view === "grid");
const perLine = computed(() => (grid.value ? Math.max(1, Math.floor((viewWidth.value - 2 * PADDING) / TILE_WIDTH)) : 1));
const lineHeight = computed(() => (grid.value ? TILE_HEIGHT : ROW_HEIGHT));
const lineCount = computed(() => Math.ceil(visible.value.length / perLine.value));

// Only the rows in view (plus a few) are rendered – folders can have tens of thousands of entries.
const firstLine = computed(() => Math.max(0, Math.floor((scrollTop.value - PADDING) / lineHeight.value) - 4));
const lastLine = computed(() =>
  Math.min(lineCount.value, Math.ceil((scrollTop.value + viewHeight.value) / lineHeight.value) + 4),
);
const slice = computed(() => {
  const start = firstLine.value * perLine.value;
  return visible.value.slice(start, lastLine.value * perLine.value).map((entry, i) => ({ entry, index: start + i }));
});

let resizeObserver: ResizeObserver | undefined;
onMounted(() => {
  resizeObserver = new ResizeObserver(([e]) => {
    viewWidth.value = e.contentRect.width;
    viewHeight.value = e.contentRect.height;
  });
  resizeObserver.observe(scroller.value!);
});
onUnmounted(() => resizeObserver?.disconnect());

function ensureVisible(index: number) {
  const el = scroller.value;
  if (!el || index < 0) return;
  const top = Math.floor(index / perLine.value) * lineHeight.value + PADDING;
  if (top < el.scrollTop) el.scrollTop = top - PADDING;
  else if (top + lineHeight.value > el.scrollTop + el.clientHeight) el.scrollTop = top + lineHeight.value - el.clientHeight + PADDING;
}

watch(
  () => [state.path, state.focused] as const,
  async ([path], [oldPath]) => {
    await nextTick();
    if (path !== oldPath) {
      if (scroller.value) scroller.value.scrollTop = 0;
      anchor.value = state.focused;
    }
    ensureVisible(visible.value.findIndex((e) => e.path === state.focused));
  },
);

// ---------------------------------------------------------------------------
// Mouse

function onItemClick(event: MouseEvent, entry: Entry) {
  if (event.ctrlKey) toggleSelected(entry.path);
  else if (event.shiftKey) {
    selectRange(entry.path, anchor.value);
    state.focused = entry.path;
    return;
  } else selectOnly(entry.path);
  anchor.value = entry.path;
}

function onBackgroundMousedown(event: MouseEvent) {
  if (event.button === 0 && !(event.target as HTMLElement).closest("[data-path]") && !event.ctrlKey) selectOnly("");
}

function onContextmenu(event: MouseEvent) {
  const path = (event.target as HTMLElement).closest<HTMLElement>("[data-path]")?.dataset.path;
  menuOnEntry.value = !!path;
  if (!path) selectOnly("");
  else if (!state.selected.has(path)) selectOnly(path);
}

// ---------------------------------------------------------------------------
// Keyboard

let typed = "";
let typedAt = 0;

function moveTo(index: number, event: KeyboardEvent) {
  event.preventDefault();
  const list = visible.value;
  const entry = list[Math.max(0, Math.min(index, list.length - 1))];
  if (!entry) return;
  if (event.shiftKey) {
    selectRange(entry.path, anchor.value);
    state.focused = entry.path;
    return;
  }
  if (event.ctrlKey) state.focused = entry.path;
  else selectOnly(entry.path);
  anchor.value = entry.path;
}

function onKeydown(event: KeyboardEvent) {
  const list = visible.value;
  const i = list.findIndex((e) => e.path === state.focused);
  const page = Math.max(1, Math.floor(viewHeight.value / lineHeight.value) - 1) * perLine.value;
  switch (event.key) {
    case "ArrowDown":
      return moveTo(i < 0 ? 0 : i + perLine.value, event);
    case "ArrowUp":
      return moveTo(i < 0 ? 0 : i - perLine.value, event);
    case "ArrowRight":
      if (grid.value && !event.altKey) moveTo(i + 1, event);
      return;
    case "ArrowLeft":
      if (grid.value && !event.altKey) moveTo(Math.max(0, i - 1), event);
      return;
    case "PageDown":
      return moveTo(i + page, event);
    case "PageUp":
      return moveTo(Math.max(0, i - page), event);
    case "Home":
      return moveTo(0, event);
    case "End":
      return moveTo(list.length - 1, event);
    case "Enter":
      if (event.altKey) return;
      event.preventDefault();
      return openSelection();
    case " ":
      if (event.ctrlKey && state.focused) {
        event.preventDefault();
        toggleSelected(state.focused);
      }
      return;
  }
  // Type-ahead: jump to the first entry starting with the typed letters.
  if (event.key.length === 1 && !event.ctrlKey && !event.altKey && !event.metaKey) {
    const now = Date.now();
    typed = now - typedAt > 800 ? event.key : typed + event.key;
    typedAt = now;
    const prefix = typed.toLowerCase();
    const hit = list.find((e) => e.name.toLowerCase().startsWith(prefix));
    if (hit) {
      selectOnly(hit.path);
      anchor.value = hit.path;
    }
  }
}

// Size and play time are read for the rows in view only, when one of those columns is shown.
watch(
  () => [slice.value, settings.columns.includes("dimensions") || settings.columns.includes("duration")] as const,
  ([rows, wanted]) => {
    if (wanted && !grid.value) requestMedia(rows.map((r) => r.entry).filter(hasMedia));
  },
);

const sortColumns: { key: SortKey; label: string; class: string }[] = [
  { key: "name", label: "Name", class: "pl-8" },
  { key: "modified", label: "Geändert", class: "" },
  { key: "type", label: "Typ", class: "" },
  { key: "size", label: "Größe", class: "justify-end pr-3" },
];
</script>

<template>
  <div class="flex h-full min-w-0 flex-col">
    <div v-if="!grid" class="grid shrink-0 overflow-hidden border-b border-border px-1.5 text-xs font-medium text-muted-foreground" :style="gridColumns">
      <button
        v-for="column in sortColumns.filter((c) => !compact || c.key !== 'type')"
        :key="column.key"
        class="flex h-7 items-center gap-1 px-2 transition-colors hover:text-foreground"
        :class="[column.class, settings.sortKey === column.key && 'text-foreground']"
        @click="sortBy(column.key)"
      >
        {{ column.label }}
        <template v-if="settings.sortKey === column.key">
          <ArrowUp v-if="settings.ascending" class="size-3" />
          <ArrowDown v-else class="size-3" />
        </template>
      </button>
      <template v-for="column in extraColumns" :key="column.key">
        <button
          v-if="column.key === 'created'"
          class="flex h-7 items-center gap-1 px-2 transition-colors hover:text-foreground"
          :class="settings.sortKey === 'created' && 'text-foreground'"
          @click="sortBy('created')"
        >
          {{ column.label }}
          <template v-if="settings.sortKey === 'created'">
            <ArrowUp v-if="settings.ascending" class="size-3" />
            <ArrowDown v-else class="size-3" />
          </template>
        </button>
        <div v-else class="flex h-7 items-center px-2" :class="column.class">{{ column.label }}</div>
      </template>
      <DropdownMenuRoot>
        <DropdownMenuTrigger as-child>
          <button class="icon-btn my-0.5 size-6 [&_svg]:size-3.5" aria-label="Spalten wählen" title="Spalten wählen"><Columns3 /></button>
        </DropdownMenuTrigger>
        <DropdownMenuPortal>
          <DropdownMenuContent align="end" :side-offset="4" class="menu anim-fade">
            <DropdownMenuLabel class="px-2 py-1 text-xs text-muted-foreground">Zusätzliche Spalten</DropdownMenuLabel>
            <DropdownMenuCheckboxItem
              v-for="column in OPTIONAL"
              :key="column.key"
              class="menu-item"
              :model-value="settings.columns.includes(column.key)"
              @update:model-value="toggleColumn(column.key, $event === true)"
              @select="(event: Event) => event.preventDefault()"
            >
              <span class="grid size-4 place-items-center"><DropdownMenuItemIndicator><Check /></DropdownMenuItemIndicator></span>
              {{ column.label }}
            </DropdownMenuCheckboxItem>
          </DropdownMenuContent>
        </DropdownMenuPortal>
      </DropdownMenuRoot>
    </div>

    <ContextMenuRoot>
      <ContextMenuTrigger as-child>
        <div
          id="file-list"
          ref="scroller"
          class="group/list relative min-h-0 flex-1 overflow-x-hidden overflow-y-auto outline-none"
          tabindex="0"
          @scroll="scrollTop = ($event.target as HTMLElement).scrollTop"
          @keydown="onKeydown"
          @mousedown="onBackgroundMousedown"
          @mousedown.middle.prevent
          @auxclick="openOnMiddleClick"
          :data-drop="state.path"
          :class="drag.op && drag.target === state.path && 'ring-2 ring-accent/60 ring-inset'"
          @contextmenu="onContextmenu"
        >
          <div :style="{ height: `${lineCount * lineHeight + 2 * PADDING}px` }">
            <div class="px-1.5" :style="{ transform: `translateY(${firstLine * lineHeight + PADDING}px)` }">
              <div
                v-if="grid"
                class="grid"
                :style="{ gridTemplateColumns: `repeat(${perLine}, ${TILE_WIDTH}px)` }"
              >
                <div
                  v-for="{ entry } in slice"
                  :key="entry.path"
                  :data-path="entry.path"
                  :data-drop="entry.isDir ? entry.path : undefined"
                  class="m-0.5 flex cursor-default flex-col items-center gap-1 rounded-md border px-1.5 pt-2.5 pb-1.5 text-center"
                  :style="{ height: `${TILE_HEIGHT - 4}px` }"
                  :class="[
                    state.selected.has(entry.path) ? 'border-accent/30 bg-accent/15' : 'border-transparent hover:bg-foreground/5',
                    entry.path === state.focused && 'group-focus/list:border-accent/60',
                    (state.cut.has(entry.path) || entry.hidden) && 'opacity-50',
                    drag.op && drag.target === entry.path && '!border-accent !bg-accent/25',
                    drag.active && !drag.external && drag.paths.includes(entry.path) && 'opacity-50',
                  ]"
                  @pointerdown="beginDrag($event, entry.path)"
                  :title="entry.name"
                  @click="onItemClick($event, entry)"
                  @dblclick="openEntry(entry)"
                >
                  <EntryIcon :entry="entry" size="large" :git="gitStatus(entry)" class="size-10" :stroke-width="1.5" />
                  <RenameInput v-if="state.renaming === entry.path" :path="entry.path" :name="entry.name" class="w-full text-center" />
                  <span v-else class="line-clamp-2 w-full text-xs leading-4 break-words" :class="nameColor(gitStatus(entry))">
                    {{ entry.name }}
                  </span>
                </div>
              </div>

              <template v-else>
                <div
                  v-for="{ entry } in slice"
                  :key="entry.path"
                  :data-path="entry.path"
                  :data-drop="entry.isDir ? entry.path : undefined"
                  class="grid cursor-default items-center rounded-md border text-[13px]"
                  :style="{ height: `${ROW_HEIGHT}px`, ...gridColumns }"
                  :class="[
                    state.selected.has(entry.path) ? 'border-accent/30 bg-accent/15' : 'border-transparent hover:bg-foreground/5',
                    entry.path === state.focused && 'group-focus/list:border-accent/60',
                    (state.cut.has(entry.path) || entry.hidden) && 'opacity-50',
                    drag.op && drag.target === entry.path && '!border-accent !bg-accent/25',
                    drag.active && !drag.external && drag.paths.includes(entry.path) && 'opacity-50',
                  ]"
                  @pointerdown="beginDrag($event, entry.path)"
                  @click="onItemClick($event, entry)"
                  @dblclick="openEntry(entry)"
                >
                  <div class="flex min-w-0 items-center gap-2 px-2">
                    <EntryIcon :entry="entry" :git="gitStatus(entry)" class="size-4" />
                    <RenameInput v-if="state.renaming === entry.path" :path="entry.path" :name="entry.name" class="flex-1" />
                    <span v-else class="truncate" :class="nameColor(gitStatus(entry))">{{ entry.name }}</span>
                  </div>
                  <div class="truncate px-2 text-xs text-muted-foreground tabular-nums">{{ formatDate(entry.modified) }}</div>
                  <div v-if="!compact" class="truncate px-2 text-xs text-muted-foreground">{{ typeLabel(entry) }}</div>
                  <div class="truncate pr-3 text-right text-xs text-muted-foreground tabular-nums">
                    {{ entry.isDir ? "" : formatBytes(entry.size) }}
                  </div>
                  <template v-for="column in extraColumns" :key="column.key">
                    <div v-if="column.key === 'created'" class="truncate px-2 text-xs text-muted-foreground tabular-nums">
                      {{ formatDate(entry.created) }}
                    </div>
                    <div v-else-if="column.key === 'attributes'" class="truncate px-2 font-mono text-[11px] text-muted-foreground">
                      {{ attributeLetters(entry) }}
                    </div>
                    <div v-else-if="column.key === 'dimensions'" class="truncate pr-3 text-right text-xs text-muted-foreground tabular-nums">
                      {{ dimensions(entry) }}
                    </div>
                    <div v-else class="truncate pr-3 text-right text-xs text-muted-foreground tabular-nums">{{ duration(entry) }}</div>
                  </template>
                </div>
              </template>
            </div>
          </div>

          <div
            v-if="!visible.length"
            class="pointer-events-none absolute inset-0 flex flex-col items-center justify-center gap-2 text-muted-foreground"
          >
            <template v-if="state.loading">
              <LoaderCircle class="size-6 animate-spin" />
            </template>
            <template v-else-if="state.filter">
              <SearchX class="size-8 opacity-60" />
              <p>Keine Treffer für „{{ state.filter }}“</p>
            </template>
            <template v-else>
              <FolderOpen class="size-8 opacity-60" />
              <p>Dieser Ordner ist leer</p>
              <p v-if="!settings.showHidden && state.entries.length" class="text-xs">
                {{ state.entries.length }} versteckte Elemente – Strg+H zeigt sie an
              </p>
            </template>
          </div>
        </div>
      </ContextMenuTrigger>
      <EntryMenu :on-entry="menuOnEntry" />
    </ContextMenuRoot>
  </div>
</template>
