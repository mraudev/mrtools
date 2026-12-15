<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { ArrowRight, Pencil } from "@lucide/vue";
import EntryIcon from "./EntryIcon.vue";
import Dialog from "@mrtools/ui/components/Dialog";
import Segmented from "@mrtools/ui/components/Segmented";
import { toastError } from "@mrtools/ui/lib/toast";
import { api } from "@/lib/api";
import { defaultOptions, newNames, type RenameOptions } from "@/lib/bulkRename";
import { formatCount } from "@/lib/format";
import { refresh, state, visible } from "@/lib/store";
import { rememberRenames } from "@/lib/undo";

const open = computed({
  get: () => state.bulkRename.length > 0,
  set: (value) => !value && (state.bulkRename = []),
});

/** In the order shown in the list – numbering follows it. */
const items = computed(() => {
  const wanted = new Set(state.bulkRename);
  return visible.value.filter((e) => wanted.has(e.path));
});

const options = ref<RenameOptions>(defaultOptions());
const busy = ref(false);
watch(open, (isOpen) => isOpen && (options.value = { ...defaultOptions(), pattern: options.value.pattern }));

const names = computed(() => newNames(items.value, options.value));
const changes = computed(() => names.value.filter((n) => !n.unchanged).length);
const problems = computed(() => names.value.filter((n) => n.error).length);

const modes = [
  { value: "pattern" as const, label: "Muster" },
  { value: "replace" as const, label: "Suchen & Ersetzen" },
];
const cases = [
  { value: "keep" as const, label: "Unverändert" },
  { value: "lower" as const, label: "klein" },
  { value: "upper" as const, label: "GROSS" },
  { value: "title" as const, label: "Wörter Groß" },
];

function insert(placeholder: string) {
  options.value.pattern += placeholder;
}

async function apply() {
  const renames: [string, string][] = [];
  names.value.forEach((n, i) => !n.unchanged && renames.push([items.value[i].path, n.name]));
  if (!renames.length || problems.value) return;
  busy.value = true;
  try {
    const renamed = await api.renameMany(renames);
    rememberRenames(renames.map(([old], i) => [old, renamed[i]]));
    state.bulkRename = [];
    await refresh({ select: renamed });
  } catch (e) {
    toastError("Umbenennen fehlgeschlagen", e);
  } finally {
    busy.value = false;
  }
}
</script>

<template>
  <Dialog v-model:open="open" :title="`${formatCount(items.length)} Elemente umbenennen`" size="lg">
    <template #icon>
      <div class="grid size-8 shrink-0 place-items-center rounded-lg bg-accent/15 text-accent-text">
        <Pencil class="size-4" />
      </div>
    </template>

    <div class="flex flex-col gap-3 text-[13px]">
      <Segmented v-model="options.mode" :options="modes" class="self-start" />

      <div v-if="options.mode === 'pattern'" class="flex flex-col gap-1.5">
        <div class="flex gap-2">
          <input v-model="options.pattern" class="input h-8 flex-1 font-mono" spellcheck="false" aria-label="Muster" @keydown.enter="apply" />
          <label class="flex items-center gap-1.5 text-xs text-muted-foreground">
            Start <input v-model.number="options.start" type="number" min="0" class="input h-8 w-20" />
          </label>
        </div>
        <p class="text-xs text-muted-foreground">
          Platzhalter:
          <button class="kbd hover:text-foreground" @click="insert('{name}')">{name}</button> alter Name,
          <button class="kbd hover:text-foreground" @click="insert('{n}')">{n}</button> Nummer,
          <button class="kbd hover:text-foreground" @click="insert('{n:3}')">{n:3}</button> dreistellig (001),
          <button class="kbd hover:text-foreground" @click="insert('{datum}')">{datum}</button> Änderungsdatum
        </p>
      </div>

      <div v-else class="flex flex-col gap-1.5">
        <div class="grid grid-cols-2 gap-2">
          <input v-model="options.find" class="input h-8 font-mono" placeholder="Suchen" spellcheck="false" @keydown.enter="apply" />
          <input v-model="options.replace" class="input h-8 font-mono" placeholder="Ersetzen durch" spellcheck="false" @keydown.enter="apply" />
        </div>
        <div class="flex gap-4 text-xs">
          <label class="inline-flex items-center gap-1.5"><input v-model="options.matchCase" type="checkbox" class="size-3.5 accent-[var(--accent)]" />Groß-/Kleinschreibung beachten</label>
          <label class="inline-flex items-center gap-1.5" title="JavaScript-Ausdruck, $1 im Ersetzen für Gruppen">
            <input v-model="options.regex" type="checkbox" class="size-3.5 accent-[var(--accent)]" />Regulärer Ausdruck
          </label>
        </div>
      </div>

      <div class="flex flex-wrap items-center gap-4 text-xs">
        <label class="inline-flex items-center gap-1.5">
          <input v-model="options.keepExtension" type="checkbox" class="size-3.5 accent-[var(--accent)]" />Dateiendung beibehalten
        </label>
        <span class="inline-flex items-center gap-2">Schreibweise <Segmented v-model="options.letterCase" :options="cases" /></span>
      </div>

      <div class="max-h-80 min-h-24 overflow-y-auto rounded-lg border border-border">
        <div
          v-for="(item, i) in items"
          :key="item.path"
          class="grid grid-cols-[minmax(0,1fr)_16px_minmax(0,1fr)] items-center gap-2 border-b border-border/60 px-2 py-1 last:border-0"
        >
          <span class="flex min-w-0 items-center gap-2">
            <EntryIcon :entry="item" class="size-4 shrink-0" />
            <span class="truncate text-muted-foreground">{{ item.name }}</span>
          </span>
          <ArrowRight class="size-3.5 text-muted-foreground" />
          <span v-if="names[i].error" class="truncate text-red-500" :title="names[i].name">{{ names[i].error }}</span>
          <span v-else class="truncate" :class="names[i].unchanged ? 'text-muted-foreground' : 'font-medium'">{{ names[i].name }}</span>
        </div>
      </div>
    </div>

    <template #footer>
      <span class="text-xs text-muted-foreground">
        <template v-if="problems">{{ formatCount(problems) }} mit Problemen</template>
        <template v-else>{{ formatCount(changes) }} {{ changes === 1 ? "Name ändert" : "Namen ändern" }} sich · Strg+Z macht es rückgängig</template>
      </span>
      <div class="flex-1" />
      <button class="btn btn-outline" @click="state.bulkRename = []">Abbrechen</button>
      <button class="btn btn-primary" :disabled="busy || !!problems || !changes" @click="apply">Umbenennen</button>
    </template>
  </Dialog>
</template>
