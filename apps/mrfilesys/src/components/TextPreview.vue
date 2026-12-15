<script setup lang="ts">
import { computed } from "vue";
import hljs from "highlight.js/lib/common";
import { marked } from "marked";
import DOMPurify from "dompurify";
import { api } from "@/lib/api";
import { extension } from "@/lib/fileTypes";

const props = defineProps<{ name: string; text: string }>();

/** Longer files are cut – the preview is a glance, opening shows everything. */
const LIMIT = 20_000;

/** Extensions highlight.js does not know by itself. */
const LANGUAGES: Record<string, string> = {
  vue: "xml",
  svelte: "xml",
  htm: "xml",
  jsonc: "json",
  toml: "ini",
  cfg: "ini",
  conf: "ini",
  mjs: "javascript",
  cjs: "javascript",
  h: "c",
  hpp: "cpp",
  kt: "kotlin",
};

const ext = computed(() => extension(props.name));
const shown = computed(() => props.text.slice(0, LIMIT));

const markdown = computed(() => {
  if (ext.value !== "md" && ext.value !== "markdown") return null;
  return DOMPurify.sanitize(marked.parse(shown.value, { async: false, gfm: true }));
});

const code = computed(() => {
  const language = LANGUAGES[ext.value] ?? ext.value;
  if (markdown.value !== null || !language || !hljs.getLanguage(language)) return null;
  return hljs.highlight(shown.value, { language, ignoreIllegals: true }).value;
});

/** Links must not replace the app: web links open in the browser, others do nothing. */
function click(event: MouseEvent) {
  const link = (event.target as HTMLElement).closest("a");
  if (!link) return;
  event.preventDefault();
  const href = link.getAttribute("href") ?? "";
  if (/^https?:\/\//i.test(href)) api.openPath(href).catch(() => {});
}
</script>

<template>
  <!-- eslint-disable vue/no-v-html -- sanitized by DOMPurify / escaped by highlight.js -->
  <div
    v-if="markdown !== null"
    class="md-preview max-h-96 w-full overflow-auto rounded-md border border-border bg-card p-3 text-xs select-text"
    @click="click"
    v-html="markdown"
  />
  <pre
    v-else
    class="max-h-80 w-full overflow-auto rounded-md border border-border bg-card p-2 font-mono text-[11px] leading-4 whitespace-pre select-text"
  ><code v-if="code !== null" class="hljs" v-html="code" /><template v-else>{{ shown }}</template></pre>
</template>
