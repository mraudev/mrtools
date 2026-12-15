<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { Channel } from "@tauri-apps/api/core";
import { CopyCheck, FolderSearch, LoaderCircle, Trash } from "@lucide/vue";
import EntryIcon from "./EntryIcon.vue";
import Dialog from "@mrtools/ui/components/Dialog";
import { toastError } from "@mrtools/ui/lib/toast";
import { deletePaths, openEntry, showInExplorer } from "@/lib/actions";
import { api } from "@/lib/api";
import { formatBytes, formatCount } from "@/lib/format";
import { baseName, parentPath } from "@/lib/paths";
import { state } from "@/lib/store";
import type { DuplicateGroup, DuplicateProgress } from "@/lib/types";

const open = computed({
  get: () => state.duplicates !== "",
  set: (value) => !value && close(),
});

const MIN_SIZES = [
  { value: 1, label: "alle" },
  { value: 100 * 1024, label: "ab 100 KB" },
  { value: 1024 ** 2, label: "ab 1 MB" },
  { value: 100 * 1024 ** 2, label: "ab 100 MB" },
];
const minSize = ref(1024 ** 2);
const groups = ref<DuplicateGroup[] | null>(null);
const progress = ref<DuplicateProgress | null>(null);
const running = ref(false);
/** Paths ticked for the recycle bin. */
const marked = ref(new Set<string>());

const markedSize = computed(() =>
  (groups.value ?? []).reduce((sum, g) => sum + g.size * g.paths.filter((p) => marked.value.has(p)).length, 0),
);
const wasted = computed(() => (groups.value ?? []).reduce((sum, g) => sum + g.size * (g.paths.length - 1), 0));

async function run() {
  const dir = state.duplicates;
  running.value = true;
  groups.value = null;
  progress.value = null;
  marked.value = new Set();
  const events = new Channel<DuplicateProgress>();
  events.onmessage = (p) => (progress.value = p);
  try {
    const found = await api.findDuplicates(dir, minSize.value, events);
    if (state.duplicates === dir) groups.value = found;
  } catch (e) {
    if (String(e) !== "Abgebrochen") toastError("Suche nach doppelten Dateien fehlgeschlagen", e);
  } finally {
    running.value = false;
  }
}

function close() {
  if (running.value) api.cancelDuplicates();
  state.duplicates = "";
  groups.value = null;
}

watch(
  () => state.duplicates,
  (dir) => dir && run(),
);

function toggle(path: string) {
  const next = new Set(marked.value);
  if (!next.delete(path)) next.add(path);
  marked.value = next;
}

/** In each group all but the first one – a start the user can change. */
function markAllButFirst() {
  marked.value = new Set((groups.value ?? []).flatMap((g) => g.paths.slice(1)));
}

async function recycle() {
  const paths = [...marked.value];
  await deletePaths(paths);
  // What was deleted leaves its group; groups of one are no duplicates any more.
  groups.value = (groups.value ?? [])
    .map((g) => ({ ...g, paths: g.paths.filter((p) => !marked.value.has(p)) }))
    .filter((g) => g.paths.length > 1);
  marked.value = new Set();
}

/** Folder relative to the searched one – shorter and tells the copies apart. */
const where = (path: string) => {
  const folder = parentPath(path);
  const base = state.duplicates;
  return folder.length > base.length ? `…${folder.slice(base.length)}` : baseName(folder) || folder;
};
</script>

<template>
  <Dialog v-model:open="open" title="Doppelte Dateien" :description="state.duplicates" size="xl">
    <template #icon>
      <div class="grid size-8 shrink-0 place-items-center rounded-lg bg-accent/15 text-accent-text">
        <CopyCheck class="size-4" />
      </div>
    </template>

    <div class="flex flex-col gap-3 text-[13px]">
      <div class="flex items-center gap-2 text-xs">
        Dateigröße
        <select v-model.number="minSize" class="input h-7 w-auto" :disabled="running" @change="run">
          <option v-for="option in MIN_SIZES" :key="option.value" :value="option.value">{{ option.label }}</option>
        </select>
        <div class="flex-1" />
        <template v-if="groups?.length">
          {{ formatCount(groups.length) }} {{ groups.length === 1 ? "Gruppe" : "Gruppen" }} · {{ formatBytes(wasted) }} doppelt belegt
          <button class="btn btn-outline h-7 text-xs" @click="markAllButFirst">Alle bis auf eine markieren</button>
        </template>
      </div>

      <div v-if="running" class="flex flex-col items-center gap-2 py-10 text-xs text-muted-foreground">
        <LoaderCircle class="size-5 animate-spin" />
        <template v-if="!progress">Dateien werden gesucht …</template>
        <template v-else>
          {{ formatCount(progress.files) }} Dateien · Inhalte verglichen: {{ formatCount(progress.checked) }} von
          {{ formatCount(progress.total) }}
        </template>
      </div>

      <p v-else-if="groups && !groups.length" class="py-10 text-center text-xs text-muted-foreground">Keine doppelten Dateien gefunden.</p>

      <div v-else-if="groups" class="max-h-[55vh] overflow-y-auto rounded-lg border border-border">
        <div v-for="group in groups" :key="group.paths[0]" class="border-b border-border/60 py-1 last:border-0">
          <p class="px-2 py-0.5 text-[11px] font-medium text-muted-foreground tabular-nums">
            {{ formatCount(group.paths.length) }} × {{ formatBytes(group.size) }}
          </p>
          <label
            v-for="path in group.paths"
            :key="path"
            class="group flex h-7 cursor-pointer items-center gap-2 px-2 hover:bg-muted/60"
            :class="marked.has(path) && 'text-muted-foreground line-through'"
          >
            <input type="checkbox" class="size-3.5 accent-[var(--accent)]" :checked="marked.has(path)" @change="toggle(path)" />
            <EntryIcon :entry="{ name: baseName(path), isDir: false, link: false }" class="size-4 shrink-0" />
            <span class="min-w-0 truncate" @dblclick.prevent="openEntry({ path, isDir: false })">{{ baseName(path) }}</span>
            <span class="min-w-0 flex-1 truncate text-xs text-muted-foreground" :title="path">{{ where(path) }}</span>
            <button
              class="icon-btn size-6 opacity-0 group-hover:opacity-100 [&_svg]:size-3.5"
              aria-label="Im Explorer zeigen"
              @click.prevent="showInExplorer(path)"
            >
              <FolderSearch />
            </button>
          </label>
        </div>
      </div>
    </div>

    <template #footer>
      <span class="text-xs text-muted-foreground">Doppelklick öffnet eine Datei · Strg+Z holt Gelöschtes zurück</span>
      <div class="flex-1" />
      <button class="btn btn-outline" @click="close">Schließen</button>
      <button class="btn btn-primary" :disabled="!marked.size" @click="recycle">
        <Trash />{{ formatCount(marked.size) }} in den Papierkorb ({{ formatBytes(markedSize) }})
      </button>
    </template>
  </Dialog>
</template>
