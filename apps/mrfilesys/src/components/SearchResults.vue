<script setup lang="ts">
import { computed, nextTick, ref, watch } from "vue";
import {
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuPortal,
  ContextMenuRoot,
  ContextMenuSeparator,
  ContextMenuTrigger,
} from "reka-ui";
import {
  ArrowDown,
  ArrowUp,
  ClipboardCopy,
  Copy,
  DatabaseZap,
  ExternalLink,
  FolderOpen,
  FolderSearch,
  Info,
  LoaderCircle,
  RefreshCw,
  Scissors,
  SearchX,
  Trash,
  X,
} from "@lucide/vue";
import EntryIcon from "./EntryIcon.vue";
import Tip from "@mrtools/ui/components/Tip";
import { copyPaths, copyToClipboard, deletePaths, openEntry, openProperties, showInExplorer } from "@/lib/actions";
import { formatBytes, formatCount, formatDate } from "@/lib/format";
import { baseName, parentPath } from "@/lib/paths";
import { LIMIT, rebuildIndex, refreshSearch, search } from "@/lib/search";
import { parseQuery } from "@/lib/searchFilter";
import { navigate, settings, state } from "@/lib/store";
import type { SearchHit } from "@/lib/types";

const COLUMNS = "grid-cols-[minmax(200px,2fr)_minmax(160px,3fr)_140px_90px]";

const list = ref<HTMLElement>();

type SortKey = "name" | "folder" | "modified" | "size";
/** `null`: as found (best matches first; with a size or date filter largest or newest first). */
const sortKey = ref<SortKey | null>(null);
const ascending = ref(true);
const collator = new Intl.Collator("de", { numeric: true, sensitivity: "base" });

const hits = computed(() => {
  const key = sortKey.value;
  if (!key) return search.hits;
  const dir = ascending.value ? 1 : -1;
  const value = (h: SearchHit) => (key === "name" ? h.name : key === "folder" ? parentPath(h.path) : "");
  return [...search.hits].sort((a, b) => {
    if (key === "size") return (a.size - b.size) * dir;
    if (key === "modified") return (a.modified - b.modified) * dir;
    return collator.compare(value(a), value(b)) * dir;
  });
});

/** Click on a column: sorted by it, again: the other way round, a third time: as found. */
function sortBy(key: SortKey) {
  if (sortKey.value !== key) {
    sortKey.value = key;
    // Newest and largest first feels natural for these columns.
    ascending.value = key === "name" || key === "folder";
  } else if (ascending.value === (key === "name" || key === "folder")) ascending.value = !ascending.value;
  else sortKey.value = null;
}

const columns: { key: SortKey; label: string; class: string }[] = [
  { key: "name", label: "Name", class: "pl-8" },
  { key: "folder", label: "Ordner", class: "" },
  { key: "modified", label: "Geändert", class: "" },
  { key: "size", label: "Größe", class: "justify-end" },
];
const selected = ref(new Set<string>());
/** Keyboard cursor (a path) and start of Shift ranges. */
const focused = ref("");
let anchor = "";

const cursor = computed(() => Math.max(0, hits.value.findIndex((h) => h.path === focused.value)));
const hit = computed(() => hits.value[cursor.value]);
const chosen = computed(() => hits.value.filter((h) => selected.value.has(h.path)));
const paths = computed(() => chosen.value.map((h) => h.path));
const single = computed(() => (chosen.value.length === 1 ? chosen.value[0] : undefined));

// New results keep what is still there – after deleting, the rest stays selected.
watch(
  () => search.hits,
  (hits) => {
    const present = new Set(hits.map((h) => h.path));
    selected.value = new Set([...selected.value].filter((p) => present.has(p)));
    if (!present.has(focused.value)) focused.value = anchor = hits[0]?.path ?? "";
  },
);

function selectRange(to: string) {
  const a = Math.max(0, hits.value.findIndex((h) => h.path === anchor));
  const b = hits.value.findIndex((h) => h.path === to);
  const [from, end] = a <= b ? [a, b] : [b, a];
  selected.value = new Set(hits.value.slice(from, end + 1).map((h) => h.path));
}

function onClick(event: MouseEvent, h: SearchHit) {
  if (event.shiftKey) selectRange(h.path);
  else if (event.ctrlKey) {
    const next = new Set(selected.value);
    if (!next.delete(h.path)) next.add(h.path);
    selected.value = next;
  } else selected.value = new Set([h.path]);
  focused.value = h.path;
  if (!event.shiftKey) anchor = h.path;
}

function onContextmenu(h: SearchHit) {
  if (!selected.value.has(h.path)) selected.value = new Set([h.path]);
  focused.value = anchor = h.path;
}

/** What is highlighted: the first plain search term in names, the whole query in file contents. */
const term = computed(() => {
  const query = state.filter.trim().toLowerCase();
  if (search.content) return query;
  return parseQuery(query)
    .text.split(/\s+/)
    .find((t) => t && !/[*?\\]/.test(t));
});

/** `text` split around the search term, for highlighting. */
function parts(text: string, highlight = !search.content): [string, string, string] {
  const t = term.value;
  const i = t && highlight ? text.toLowerCase().indexOf(t) : -1;
  if (!t || i < 0) return [text, "", ""];
  return [text.slice(0, i), text.slice(i, i + t.length), text.slice(i + t.length)];
}

function openFolder(h: SearchHit) {
  navigate(parentPath(h.path), { select: h.path });
}

/** Moves the cursor; with Shift the selection grows from the anchor. */
async function move(index: number, extend: boolean) {
  const i = Math.max(0, Math.min(index, hits.value.length - 1));
  const path = hits.value[i]?.path;
  if (!path) return;
  focused.value = path;
  if (extend) selectRange(path);
  else {
    selected.value = new Set([path]);
    anchor = path;
  }
  await nextTick();
  list.value?.querySelector(`[data-index="${i}"]`)?.scrollIntoView({ block: "nearest" });
}

function onKeydown(event: KeyboardEvent) {
  const page = 15;
  const ctrl = event.ctrlKey && !event.altKey;
  const key = event.key.toLowerCase();
  const shift = event.shiftKey;
  const keys: Record<string, () => unknown> = {
    ArrowDown: () => move(cursor.value + 1, shift),
    ArrowUp: () =>
      cursor.value === 0 && !shift ? document.getElementById("search")?.focus() : move(cursor.value - 1, shift),
    PageDown: () => move(cursor.value + page, shift),
    PageUp: () => move(cursor.value - page, shift),
    Home: () => move(0, shift),
    End: () => move(hits.value.length - 1, shift),
    Enter: () => hit.value && (ctrl ? openFolder(hit.value) : openEntry(hit.value)),
    Delete: () => deletePaths(paths.value, shift),
  };
  let action = event.altKey ? undefined : keys[event.key];
  if (ctrl && key === "a") action = () => (selected.value = new Set(hits.value.map((h) => h.path)));
  if (ctrl && key === "c") action = () => (shift ? copyPaths(paths.value) : copyToClipboard(paths.value, false));
  if (ctrl && key === "x") action = () => copyToClipboard(paths.value, true);
  if (event.altKey && event.key === "Enter") action = () => paths.value.length && openProperties(paths.value);
  if (action) {
    // Not on to the window – its keys act on the (hidden) folder.
    event.preventDefault();
    event.stopPropagation();
    action();
  }
}

function since(ms: number) {
  if (!ms) return "";
  const minutes = Math.round((Date.now() - ms) / 60_000);
  if (minutes < 1) return "gerade eben";
  if (minutes < 60) return `vor ${minutes} min`;
  return `von ${formatDate(ms)}`;
}
</script>

<template>
  <div class="flex h-full min-w-0 flex-col">
    <div class="flex h-10 shrink-0 items-center gap-3 border-b border-border px-3 text-xs text-muted-foreground">
      <span v-if="search.content" class="min-w-0 truncate tabular-nums">
        <LoaderCircle v-if="search.loading" class="mr-1 inline size-3.5 animate-spin" />
        <span class="font-medium text-foreground">{{ formatCount(search.total) }} {{ search.total === 1 ? "Datei" : "Dateien" }}</span>
        mit „{{ state.filter.trim() }}“ in {{ baseName(state.path) }} und Unterordnern
        · {{ formatCount(search.files) }} durchsucht
        <template v-if="search.total > LIMIT"> · die ersten {{ formatCount(LIMIT) }}</template>
        <template v-if="!search.loading"> · {{ search.elapsedMs }} ms</template>
        <template v-if="selected.size"> · {{ formatCount(selected.size) }} ausgewählt</template>
      </span>
      <span v-else-if="search.loading" class="inline-flex items-center gap-1.5">
        <LoaderCircle class="size-3.5 animate-spin" />{{ search.reading ? "Ordner wird eingelesen …" : "Suche …" }}
      </span>
      <span v-else-if="!search.everywhere || search.status.entries" class="min-w-0 truncate tabular-nums">
        <span class="font-medium text-foreground">{{ formatCount(search.total) }} Treffer</span>
        {{ search.everywhere ? "auf allen Laufwerken" : `in ${baseName(state.path)} und Unterordnern` }}
        <template v-if="search.total > LIMIT"> · die ersten {{ formatCount(LIMIT) }}</template>
        · {{ search.elapsedMs }} ms
        <template v-if="selected.size"> · {{ formatCount(selected.size) }} ausgewählt</template>
        <span v-if="search.refreshing" class="ml-1 inline-flex items-center gap-1" title="Die Treffer stammen vom letzten Einlesen und werden gleich aktualisiert">
          · <LoaderCircle class="size-3 animate-spin" />wird aktualisiert</span
        >
      </span>
      <span v-if="search.invalid.length && !search.content" class="shrink-0 text-amber-600 dark:text-amber-400">
        Unbekannter Filter: {{ search.invalid.join(", ") }}
      </span>
      <div class="flex-1" />
      <template v-if="search.content">
        <input
          v-model.lazy="settings.contentPatterns"
          class="input h-6 w-40 shrink-0 px-2 text-xs"
          placeholder="Dateitypen, z. B. *.ts, md"
          title="Nur diese Dateien durchsuchen – leer: alle Textdateien (.git und node_modules werden übersprungen)"
          spellcheck="false"
          @keydown.enter="($event.target as HTMLInputElement).blur()"
        />
        <label
          class="inline-flex shrink-0 cursor-pointer items-center gap-1.5"
          title="Auch den Text von PDF-, Word-, Excel-, PowerPoint- und OpenDocument-Dateien durchsuchen (langsamer)"
        >
          <input v-model="settings.contentDocuments" type="checkbox" class="size-3.5 accent-[var(--accent)]" />PDF/Office
        </label>
      </template>
      <Tip
        v-if="!search.everywhere"
        :text="search.content ? 'Neu suchen (F5)' : 'Neu suchen (F5) – Ordner außerhalb des Index (USB, Netz) werden dabei neu eingelesen'"
        side="bottom"
      >
        <button class="icon-btn size-6 [&_svg]:size-3.5" aria-label="Neu suchen" :disabled="search.loading" @click="refreshSearch">
          <RefreshCw />
        </button>
      </Tip>
      <span v-else-if="search.status.building" class="inline-flex items-center gap-1.5 tabular-nums">
        <LoaderCircle class="size-3.5 animate-spin text-accent-text" />
        Index wird erneuert … {{ formatCount(search.status.scanned) }} gelesen
      </span>
      <span v-else-if="search.status.entries" class="tabular-nums">
        Index: {{ formatCount(search.status.entries) }} Einträge,
        {{ search.status.watching ? "laufend aktuell" : since(search.status.builtAt) }}
      </span>
      <Tip v-if="search.everywhere" text="Index komplett neu einlesen" side="bottom">
        <button class="icon-btn size-6 [&_svg]:size-3.5" aria-label="Index erneuern" :disabled="search.status.building" @click="rebuildIndex">
          <RefreshCw />
        </button>
      </Tip>
    </div>

    <div v-if="search.everywhere && !search.status.entries" class="flex flex-1 flex-col items-center justify-center gap-2 p-6 text-center text-muted-foreground">
      <DatabaseZap class="size-8 opacity-60" />
      <p class="font-medium text-foreground">Der Suchindex wird aufgebaut</p>
      <p class="max-w-sm text-xs">
        mrfilesys liest einmal alle Dateinamen der lokalen Laufwerke ein – danach findet die Suche alles sofort.
        <template v-if="search.status.scanned"><br />{{ formatCount(search.status.scanned) }} Einträge gelesen …</template>
      </p>
    </div>

    <template v-else>
      <div class="grid shrink-0 border-b border-border px-1.5 text-xs font-medium text-muted-foreground" :class="COLUMNS">
        <button
          v-for="column in columns"
          :key="column.key"
          class="flex h-7 items-center gap-1 px-2 transition-colors hover:text-foreground"
          :class="[column.class, sortKey === column.key && 'text-foreground']"
          :title="search.total > LIMIT ? `Sortiert die ersten ${formatCount(LIMIT)} Treffer` : undefined"
          @click="sortBy(column.key)"
        >
          {{ column.label }}
          <template v-if="sortKey === column.key">
            <ArrowUp v-if="ascending" class="size-3" />
            <ArrowDown v-else class="size-3" />
          </template>
        </button>
      </div>

      <ContextMenuRoot>
        <ContextMenuTrigger as-child>
          <div
            id="search-results"
            ref="list"
            class="group/list min-h-0 flex-1 overflow-y-auto p-1.5 outline-none"
            tabindex="0"
            @keydown="onKeydown"
          >
            <div
              v-for="(h, i) in hits"
              :key="h.path"
              :data-index="i"
              class="cursor-default rounded-md border text-[13px]"
              :class="[
                selected.has(h.path) ? 'border-accent/30 bg-accent/15' : 'border-transparent hover:bg-foreground/5',
                h.path === focused && 'group-focus/list:border-accent/60',
                state.cut.has(h.path) && 'opacity-50',
              ]"
              :title="h.path"
              @click="onClick($event, h)"
              @dblclick="openEntry(h)"
              @contextmenu="onContextmenu(h)"
            >
              <div class="grid h-7 items-center" :class="COLUMNS">
                <div class="flex min-w-0 items-center gap-2 px-2">
                  <EntryIcon :entry="{ name: h.name, isDir: h.isDir, link: false, path: h.path }" class="size-4" />
                  <span class="truncate">
                    {{ parts(h.name)[0] }}<mark class="rounded-sm bg-accent/30 text-inherit">{{ parts(h.name)[1] }}</mark>{{ parts(h.name)[2] }}
                  </span>
                </div>
                <button
                  class="truncate px-2 text-left text-xs text-muted-foreground hover:text-accent-text hover:underline"
                  @click.stop="openFolder(h)"
                >
                  {{ parentPath(h.path) }}
                </button>
                <div class="truncate px-2 text-xs text-muted-foreground tabular-nums">{{ formatDate(h.modified) }}</div>
                <div class="truncate px-2 text-right text-xs text-muted-foreground tabular-nums">
                  {{ h.isDir ? "" : formatBytes(h.size) }}
                </div>
              </div>
              <!-- Content search: the first matching lines. -->
              <div v-for="m in h.matches" :key="m.line" class="flex h-5 min-w-0 items-center gap-2 pr-2 text-xs">
                <span class="w-14 shrink-0 text-right text-muted-foreground tabular-nums">{{ m.line }}</span>
                <span class="truncate font-mono whitespace-pre text-foreground/80"
                  >{{ parts(m.text, true)[0] }}<mark class="rounded-sm bg-accent/30 text-inherit">{{ parts(m.text, true)[1] }}</mark
                  >{{ parts(m.text, true)[2] }}</span
                >
              </div>
              <div v-if="h.matches && h.count && h.count > h.matches.length" class="pb-1 pl-16 text-xs text-muted-foreground">
                + {{ formatCount(h.count - h.matches.length) }} weitere {{ h.count - h.matches.length === 1 ? "Zeile" : "Zeilen" }}
              </div>
            </div>

            <div
              v-if="!hits.length && !search.loading"
              class="flex h-full flex-col items-center justify-center gap-2 text-muted-foreground"
            >
              <SearchX class="size-8 opacity-60" />
              <p>Nichts gefunden für „{{ state.filter.trim() }}“</p>
              <p v-if="search.content" class="text-xs">
                Durchsucht werden Textdateien<template v-if="settings.contentDocuments">, PDF und Office</template> – ohne
                <span class="kbd">.git</span> und <span class="kbd">node_modules</span>
              </p>
              <template v-else>
                <p class="text-xs">Tipp: <span class="kbd">*.pdf</span> für Endungen, <span class="kbd">projekte\ bericht</span> für Teile des Pfads</p>
                <p class="text-xs">
                  Filter: <span class="kbd">größe:&gt;1GB</span> <span class="kbd">geändert:heute</span> (gestern, woche, monat,
                  <span class="kbd">&lt;2026-01-01</span>) <span class="kbd">typ:bild</span> (video, audio, dokument, archiv, ordner, …)
                </p>
              </template>
            </div>
          </div>
        </ContextMenuTrigger>
        <ContextMenuPortal>
          <ContextMenuContent v-if="paths.length" class="menu anim-pop">
            <template v-if="single">
              <ContextMenuItem class="menu-item font-medium" @select="openEntry(single)">
                <FolderOpen v-if="single.isDir" /><ExternalLink v-else />Öffnen<span class="kbd ml-auto font-normal">Enter</span>
              </ContextMenuItem>
              <ContextMenuItem class="menu-item" @select="openFolder(single)">
                <FolderOpen />Ordner öffnen<span class="kbd ml-auto">Strg+Enter</span>
              </ContextMenuItem>
              <ContextMenuItem class="menu-item" @select="showInExplorer(single.path)"><FolderSearch />Im Explorer zeigen</ContextMenuItem>
              <ContextMenuSeparator class="menu-separator" />
            </template>
            <ContextMenuItem class="menu-item" @select="copyToClipboard(paths, true)">
              <Scissors />Ausschneiden<span class="kbd ml-auto">Strg+X</span>
            </ContextMenuItem>
            <ContextMenuItem class="menu-item" @select="copyToClipboard(paths, false)">
              <Copy />Kopieren<span class="kbd ml-auto">Strg+C</span>
            </ContextMenuItem>
            <ContextMenuItem class="menu-item" @select="copyPaths(paths)">
              <ClipboardCopy />{{ paths.length > 1 ? "Pfade kopieren" : "Pfad kopieren" }}
              <span class="kbd ml-auto">Strg+Umschalt+C</span>
            </ContextMenuItem>
            <ContextMenuSeparator class="menu-separator" />
            <ContextMenuItem class="menu-item" @select="deletePaths(paths)">
              <Trash />In den Papierkorb<span class="kbd ml-auto">Entf</span>
            </ContextMenuItem>
            <ContextMenuItem class="menu-item text-red-500 [&_svg]:!text-red-500" @select="deletePaths(paths, true)">
              <X />Endgültig löschen …<span class="kbd ml-auto">Umschalt+Entf</span>
            </ContextMenuItem>
            <ContextMenuSeparator class="menu-separator" />
            <ContextMenuItem class="menu-item" @select="openProperties(paths)">
              <Info />Eigenschaften<span class="kbd ml-auto">Alt+Enter</span>
            </ContextMenuItem>
          </ContextMenuContent>
        </ContextMenuPortal>
      </ContextMenuRoot>
    </template>
  </div>
</template>
