<script setup lang="ts">
import { computed } from "vue";
import {
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuPortal,
  ContextMenuSeparator,
  ContextMenuSub,
  ContextMenuSubContent,
  ContextMenuSubTrigger,
} from "reka-ui";
import {
  AppWindow,
  FileArchive,
  PackageOpen,
  ChevronRight,
  ClipboardCopy,
  ClipboardPaste,
  Copy,
  ExternalLink,
  FilePlus,
  FolderOpen,
  FolderPlus,
  FolderSearch,
  Info,
  PanelTop,
  Pencil,
  Plus,
  RefreshCw,
  Scissors,
  SquareTerminal,
  Star,
  StarOff,
  Trash,
  X,
} from "@lucide/vue";
import {
  copyPaths,
  copyToClipboard,
  createNew,
  deletePaths,
  openSelection,
  openTerminal,
  openWith,
  paste,
  showInExplorer,
  openProperties,
  startRename,
} from "@/lib/actions";
import { archiveRoot, compressPaths, extractPaths, inArchive, isZip } from "@/lib/archive";
import { openTab } from "@/lib/tabs";
import { parentPath } from "@/lib/paths";
import { isFavorite, refresh, selectedEntries, state, toggleFavorite } from "@/lib/store";

/** `onEntry`: opened on a (selected) entry, otherwise on the empty folder background. */
const props = defineProps<{ onEntry: boolean }>();

const entries = computed(() => (props.onEntry ? selectedEntries.value : []));
const paths = computed(() => entries.value.map((e) => e.path));
const single = computed(() => (entries.value.length === 1 ? entries.value[0] : undefined));
const inside = computed(() => inArchive(state.path));
/** Unpacked next to the archive, or – for ZIP files – in the current folder. */
const extractTarget = computed(() => {
  if (inside.value) return parentPath(archiveRoot(state.path));
  return entries.value.every((e) => !e.isDir && isZip(e.path)) ? state.path : "";
});
</script>

<template>
  <ContextMenuPortal>
    <ContextMenuContent class="menu anim-pop">
      <template v-if="entries.length">
        <ContextMenuItem class="menu-item font-medium" @select="openSelection">
          <FolderOpen v-if="entries[0].isDir" /><ExternalLink v-else />Öffnen
          <span class="kbd ml-auto font-normal">Enter</span>
        </ContextMenuItem>
        <ContextMenuItem v-if="single?.isDir" class="menu-item" @select="openTab(single.path, true)">
          <PanelTop />In neuem Tab öffnen<span class="kbd ml-auto">Mittelklick</span>
        </ContextMenuItem>
        <ContextMenuItem v-if="single && !single.isDir" class="menu-item" @select="openWith(single.path)">
          <AppWindow />Öffnen mit …
        </ContextMenuItem>
        <ContextMenuItem v-if="single?.isDir" class="menu-item" @select="openTerminal(single.path)">
          <SquareTerminal />Terminal hier öffnen
        </ContextMenuItem>
        <ContextMenuItem v-if="single" class="menu-item" @select="showInExplorer(single.path)">
          <FolderSearch />Im Explorer zeigen
        </ContextMenuItem>
        <ContextMenuItem v-if="single" class="menu-item" @select="toggleFavorite(single.path, single.isDir)">
          <template v-if="isFavorite(single.path)"><StarOff />Aus Favoriten entfernen</template>
          <template v-else><Star />Zu Favoriten hinzufügen</template>
        </ContextMenuItem>
        <ContextMenuSeparator class="menu-separator" />
        <ContextMenuItem class="menu-item" @select="copyToClipboard(paths, true)">
          <Scissors />Ausschneiden<span class="kbd ml-auto">Strg+X</span>
        </ContextMenuItem>
        <ContextMenuItem class="menu-item" @select="copyToClipboard(paths, false)">
          <Copy />Kopieren<span class="kbd ml-auto">Strg+C</span>
        </ContextMenuItem>
        <ContextMenuItem v-if="single?.isDir" class="menu-item" @select="paste(single.path)">
          <ClipboardPaste />In diesen Ordner einfügen
        </ContextMenuItem>
        <ContextMenuItem class="menu-item" @select="copyPaths(paths)">
          <ClipboardCopy />{{ paths.length > 1 ? "Pfade kopieren" : "Pfad kopieren" }}
          <span class="kbd ml-auto">Strg+Umschalt+C</span>
        </ContextMenuItem>
        <ContextMenuSeparator class="menu-separator" />
        <ContextMenuItem class="menu-item" @select="startRename(paths[0], paths)">
          <Pencil />{{ single ? "Umbenennen" : "Umbenennen …" }}<span class="kbd ml-auto">F2</span>
        </ContextMenuItem>
        <ContextMenuItem class="menu-item" @select="deletePaths(paths)">
          <Trash />In den Papierkorb<span class="kbd ml-auto">Entf</span>
        </ContextMenuItem>
        <ContextMenuItem class="menu-item text-red-500 [&_svg]:!text-red-500" @select="deletePaths(paths, true)">
          <X />Endgültig löschen …<span class="kbd ml-auto">Umschalt+Entf</span>
        </ContextMenuItem>
        <ContextMenuSeparator class="menu-separator" />
        <ContextMenuItem v-if="extractTarget" class="menu-item" @select="extractPaths(paths, extractTarget)">
          <PackageOpen />{{ inside ? "Neben das Archiv entpacken" : "Entpacken" }}
        </ContextMenuItem>
        <ContextMenuItem v-if="!inside" class="menu-item" @select="compressPaths(paths)">
          <FileArchive />Als ZIP packen
        </ContextMenuItem>
        <ContextMenuSeparator class="menu-separator" />
        <ContextMenuItem class="menu-item" @select="openProperties(paths)">
          <Info />Eigenschaften<span class="kbd ml-auto">Alt+Enter</span>
        </ContextMenuItem>
      </template>

      <template v-else-if="state.path">
        <ContextMenuSub>
          <ContextMenuSubTrigger class="menu-item"><Plus />Neu<ChevronRight class="ml-auto" /></ContextMenuSubTrigger>
          <ContextMenuPortal>
            <ContextMenuSubContent class="menu anim-pop" :side-offset="4">
              <ContextMenuItem class="menu-item" @select="createNew(true)"><FolderPlus />Ordner</ContextMenuItem>
              <ContextMenuItem class="menu-item" @select="createNew(false)"><FilePlus />Textdokument</ContextMenuItem>
            </ContextMenuSubContent>
          </ContextMenuPortal>
        </ContextMenuSub>
        <ContextMenuItem class="menu-item" @select="paste()">
          <ClipboardPaste />Einfügen<span class="kbd ml-auto">Strg+V</span>
        </ContextMenuItem>
        <ContextMenuItem class="menu-item" @select="refresh()">
          <RefreshCw />Aktualisieren<span class="kbd ml-auto">F5</span>
        </ContextMenuItem>
        <ContextMenuSeparator class="menu-separator" />
        <ContextMenuItem class="menu-item" @select="openTerminal(state.path)"><SquareTerminal />Terminal hier öffnen</ContextMenuItem>
        <ContextMenuItem class="menu-item" @select="showInExplorer(state.path)"><FolderSearch />Im Explorer zeigen</ContextMenuItem>
        <ContextMenuItem class="menu-item" @select="copyPaths([state.path])"><ClipboardCopy />Pfad kopieren</ContextMenuItem>
        <ContextMenuItem class="menu-item" @select="toggleFavorite(state.path)">
          <template v-if="isFavorite(state.path)"><StarOff />Aus Favoriten entfernen</template>
          <template v-else><Star />Zu Favoriten hinzufügen</template>
        </ContextMenuItem>
        <ContextMenuSeparator class="menu-separator" />
        <ContextMenuItem class="menu-item" @select="openProperties([state.path])"><Info />Eigenschaften</ContextMenuItem>
      </template>
    </ContextMenuContent>
  </ContextMenuPortal>
</template>
