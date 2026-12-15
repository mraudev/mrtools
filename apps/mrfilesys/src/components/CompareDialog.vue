<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { ArrowLeft, ArrowLeftRight, ArrowRight, Equal, FolderSync, LoaderCircle, RefreshCw } from "@lucide/vue";
import EntryIcon from "./EntryIcon.vue";
import Dialog from "@mrtools/ui/components/Dialog";
import Segmented from "@mrtools/ui/components/Segmented";
import { toast, toastError } from "@mrtools/ui/lib/toast";
import { api } from "@/lib/api";
import { syncPlan, type Difference, type DiffState, type Direction } from "@/lib/compare";
import { formatBytes, formatCount, formatDate } from "@/lib/format";
import { baseName, normalizePath } from "@/lib/paths";
import { refresh, state } from "@/lib/store";
import { startSync } from "@/lib/transfer";
import { rememberRecycled } from "@/lib/undo";

const open = computed({
  get: () => state.compare !== null,
  set: (value) => !value && (state.compare = null),
});

const left = ref("");
const right = ref("");
const diffs = ref<Difference[] | null>(null);
const loading = ref(false);
const direction = ref<Direction>("toRight");
const mirror = ref(false);
const shown = ref<DiffState | "all">("all");

const LABELS: Record<DiffState, string> = {
  onlyLeft: "nur links",
  onlyRight: "nur rechts",
  leftNewer: "links neuer",
  rightNewer: "rechts neuer",
  different: "unterschiedlich",
};
const COLORS: Record<DiffState, string> = {
  onlyLeft: "text-sky-600 dark:text-sky-400",
  onlyRight: "text-violet-600 dark:text-violet-400",
  leftNewer: "text-emerald-600 dark:text-emerald-400",
  rightNewer: "text-amber-600 dark:text-amber-400",
  different: "text-red-500",
};
const directions = [
  { value: "toRight" as const, label: "Links → rechts", icon: ArrowRight },
  { value: "toLeft" as const, label: "Rechts → links", icon: ArrowLeft },
  { value: "both" as const, label: "Beide Richtungen", icon: ArrowLeftRight },
];

const counts = computed(() => {
  const counts: Partial<Record<DiffState, number>> = {};
  for (const d of diffs.value ?? []) counts[d.state] = (counts[d.state] ?? 0) + 1;
  return counts;
});
const visibleDiffs = computed(() =>
  (diffs.value ?? []).filter((d) => shown.value === "all" || d.state === shown.value).slice(0, 2000),
);
const plan = computed(() => syncPlan(diffs.value ?? [], left.value, right.value, direction.value, mirror.value && direction.value !== "both"));

async function run() {
  if (!left.value || !right.value) return;
  loading.value = true;
  try {
    diffs.value = await api.compareFolders(normalizePath(left.value), normalizePath(right.value));
  } catch (e) {
    diffs.value = null;
    toastError("Vergleich fehlgeschlagen", e);
  } finally {
    loading.value = false;
  }
}

watch(
  () => state.compare,
  (compare) => {
    if (!compare) return;
    left.value = compare.left;
    right.value = compare.right;
    diffs.value = null;
    shown.value = "all";
    mirror.value = false;
    if (compare.right) run();
  },
);

async function sync() {
  const { copies, recycle } = plan.value;
  if (!copies.length && !recycle.length) return;
  try {
    if (recycle.length) {
      await api.recycle(recycle);
      rememberRecycled(recycle);
    }
  } catch (e) {
    return toastError("Ersetzte Dateien konnten nicht in den Papierkorb", e);
  }
  if (copies.length) {
    await startSync(copies, `${formatCount(copies.length)} Elemente`, direction.value === "toLeft" ? left.value : right.value);
  } else {
    toast("success", `${formatCount(recycle.length)} Elemente in den Papierkorb`);
    refresh({ quiet: true });
  }
  state.compare = null;
}

const sideText = (d: Difference, side: "left" | "right") => {
  const s = d[side];
  if (!s) return "–";
  return s.isDir ? "Ordner" : `${formatBytes(s.size)} · ${formatDate(s.modified)}`;
};
</script>

<template>
  <Dialog v-model:open="open" title="Ordner vergleichen" size="xl">
    <template #icon>
      <div class="grid size-8 shrink-0 place-items-center rounded-lg bg-accent/15 text-accent-text">
        <FolderSync class="size-4" />
      </div>
    </template>

    <div class="flex flex-col gap-3 text-[13px]">
      <div class="grid grid-cols-[1fr_auto_1fr_auto] items-center gap-2">
        <input v-model="left" class="input h-8 font-mono text-xs" aria-label="Linker Ordner" spellcheck="false" @keydown.enter="run" />
        <Equal class="size-4 text-muted-foreground" />
        <input
          v-model="right"
          class="input h-8 font-mono text-xs"
          aria-label="Rechter Ordner"
          placeholder="Zweiter Ordner, z. B. D:\Sicherung\Projekte"
          spellcheck="false"
          @keydown.enter="run"
        />
        <button class="btn btn-outline h-8" :disabled="loading || !left || !right" @click="run">
          <LoaderCircle v-if="loading" class="animate-spin" /><RefreshCw v-else />Vergleichen
        </button>
      </div>

      <template v-if="diffs">
        <div class="flex flex-wrap gap-1 text-xs">
          <button class="btn h-6 px-2 text-xs" :class="shown === 'all' ? 'btn-primary' : 'btn-outline'" @click="shown = 'all'">
            Alle {{ formatCount(diffs.length) }}
          </button>
          <template v-for="(label, key) in LABELS" :key="key">
            <button
              v-if="counts[key]"
              class="btn h-6 px-2 text-xs"
              :class="shown === key ? 'btn-primary' : 'btn-outline'"
              @click="shown = key"
            >
              {{ label }} {{ formatCount(counts[key]!) }}
            </button>
          </template>
        </div>

        <p v-if="!diffs.length" class="py-8 text-center text-xs text-muted-foreground">Beide Ordner sind gleich.</p>
        <div v-else class="max-h-[45vh] overflow-y-auto rounded-lg border border-border">
          <div
            v-for="d in visibleDiffs"
            :key="d.path"
            class="grid h-7 grid-cols-[minmax(0,1fr)_110px_190px_190px] items-center gap-2 border-b border-border/50 px-2 text-xs last:border-0"
          >
            <span class="flex min-w-0 items-center gap-2" :title="d.path">
              <EntryIcon :entry="{ name: baseName(d.path), isDir: (d.left ?? d.right)!.isDir, link: false }" class="size-4 shrink-0" />
              <span class="truncate text-[13px]">{{ d.path }}</span>
            </span>
            <span :class="COLORS[d.state]">{{ LABELS[d.state] }}</span>
            <span class="truncate text-muted-foreground tabular-nums">{{ sideText(d, "left") }}</span>
            <span class="truncate text-muted-foreground tabular-nums">{{ sideText(d, "right") }}</span>
          </div>
          <p v-if="visibleDiffs.length === 2000" class="p-2 text-center text-xs text-muted-foreground">Nur die ersten 2.000 werden gezeigt.</p>
        </div>

        <div v-if="diffs.length" class="flex flex-wrap items-center gap-3 text-xs">
          Angleichen <Segmented v-model="direction" :options="directions" />
          <label v-if="direction !== 'both'" class="inline-flex items-center gap-1.5" title="Was im Ziel zusätzlich ist, wird gelöscht; Neueres im Ziel wird ersetzt">
            <input v-model="mirror" type="checkbox" class="size-3.5 accent-[var(--accent)]" />Exakt spiegeln
          </label>
        </div>
      </template>
    </div>

    <template #footer>
      <span class="text-xs text-muted-foreground">
        <template v-if="diffs?.length">
          {{ formatCount(plan.copies.length) }} kopieren
          <template v-if="plan.recycle.length"> · {{ formatCount(plan.recycle.length) }} ersetzt/entfernt (in den Papierkorb)</template>
          <template v-if="plan.skipped"> · {{ formatCount(plan.skipped) }} unverändert gelassen</template>
        </template>
      </span>
      <div class="flex-1" />
      <button class="btn btn-outline" @click="state.compare = null">Schließen</button>
      <button class="btn btn-primary" :disabled="!plan.copies.length && !plan.recycle.length" @click="sync">Angleichen</button>
    </template>
  </Dialog>
</template>
