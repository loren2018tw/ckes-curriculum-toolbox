<script setup lang="ts">
import { computed, onMounted, ref } from "vue";

const isLoading = ref(false);
const errorMessage = ref("");
const markdownContent = ref("");

function escapeHtml(text: string): string {
  return text
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");
}

function normalizeLink(url: string): string {
  const trimmed = url.trim();
  if (
    trimmed.startsWith("http://") ||
    trimmed.startsWith("https://") ||
    trimmed.startsWith("/") ||
    trimmed.startsWith("#") ||
    trimmed.startsWith("data:")
  ) {
    return trimmed;
  }

  if (trimmed.startsWith("./")) {
    return `/${trimmed.slice(2)}`;
  }

  return `/${trimmed}`;
}

function parseInlineMarkdown(text: string): string {
  let html = escapeHtml(text);

  html = html.replace(
    /!\[([^\]]*)\]\(([^)\s]+)(?:\s+"([^"]+)")?\)/g,
    (_match, alt, src, title) => {
      const normalizedSrc = normalizeLink(src);
      const titleAttr = title ? ` title="${escapeHtml(title)}"` : "";
      return `<img src="${escapeHtml(normalizedSrc)}" alt="${escapeHtml(alt)}"${titleAttr} />`;
    },
  );

  html = html.replace(/\[([^\]]+)\]\(([^)\s]+)\)/g, (_match, label, href) => {
    const normalizedHref = normalizeLink(href);
    const isExternal = normalizedHref.startsWith("http://") || normalizedHref.startsWith("https://");
    const relAttr = isExternal ? ' rel="noopener noreferrer" target="_blank"' : "";
    return `<a href="${escapeHtml(normalizedHref)}"${relAttr}>${escapeHtml(label)}</a>`;
  });

  html = html.replace(/\*\*([^*]+)\*\*/g, "<strong>$1</strong>");
  html = html.replace(/\*([^*]+)\*/g, "<em>$1</em>");

  return html;
}

function renderMarkdown(markdown: string): string {
  const lines = markdown.replace(/\r\n/g, "\n").split("\n");
  const htmlParts: string[] = [];
  let paragraphBuffer: string[] = [];
  let inCodeBlock = false;
  let codeBuffer: string[] = [];
  let listType: "ul" | "ol" | null = null;

  function flushParagraph() {
    if (paragraphBuffer.length === 0) return;
    const paragraph = paragraphBuffer.map((line) => parseInlineMarkdown(line)).join("<br />");
    htmlParts.push(`<p>${paragraph}</p>`);
    paragraphBuffer = [];
  }

  function closeList() {
    if (!listType) return;
    htmlParts.push(`</${listType}>`);
    listType = null;
  }

  function flushCodeBlock() {
    if (!inCodeBlock) return;
    htmlParts.push(`<pre><code>${escapeHtml(codeBuffer.join("\n"))}</code></pre>`);
    codeBuffer = [];
    inCodeBlock = false;
  }

  for (const line of lines) {
    const trimmedLine = line.trim();

    if (trimmedLine.startsWith("```")) {
      flushParagraph();
      closeList();

      if (inCodeBlock) {
        flushCodeBlock();
      } else {
        inCodeBlock = true;
      }
      continue;
    }

    if (inCodeBlock) {
      codeBuffer.push(line);
      continue;
    }

    if (trimmedLine === "") {
      flushParagraph();
      closeList();
      continue;
    }

    const headingMatch = /^(#{1,6})\s+(.+)$/.exec(trimmedLine);
    if (headingMatch) {
      flushParagraph();
      closeList();
      const level = headingMatch[1].length;
      htmlParts.push(
        `<h${level}>${parseInlineMarkdown(headingMatch[2])}</h${level}>`,
      );
      continue;
    }

    const unorderedMatch = /^[-*+]\s+(.+)$/.exec(trimmedLine);
    if (unorderedMatch) {
      flushParagraph();
      if (listType !== "ul") {
        closeList();
        listType = "ul";
        htmlParts.push("<ul>");
      }
      htmlParts.push(`<li>${parseInlineMarkdown(unorderedMatch[1])}</li>`);
      continue;
    }

    const orderedMatch = /^\d+\.\s+(.+)$/.exec(trimmedLine);
    if (orderedMatch) {
      flushParagraph();
      if (listType !== "ol") {
        closeList();
        listType = "ol";
        htmlParts.push("<ol>");
      }
      htmlParts.push(`<li>${parseInlineMarkdown(orderedMatch[1])}</li>`);
      continue;
    }

    paragraphBuffer.push(trimmedLine);
  }

  flushParagraph();
  closeList();
  flushCodeBlock();

  return htmlParts.join("\n");
}

const renderedHtml = computed(() => renderMarkdown(markdownContent.value));

async function loadReadme() {
  isLoading.value = true;
  errorMessage.value = "";

  try {
    const response = await fetch("/README.md");
    if (!response.ok) {
      throw new Error(`無法載入 README，狀態碼: ${response.status}`);
    }
    markdownContent.value = await response.text();
  } catch (error) {
    errorMessage.value =
      error instanceof Error ? error.message : "讀取使用說明時發生未知錯誤";
  } finally {
    isLoading.value = false;
  }
}

onMounted(() => {
  loadReadme();
});
</script>

<template>
  <v-container class="py-8">
    <v-card rounded="xl" border>
      <v-card-title class="text-h5 font-weight-bold px-6 py-5">
        使用說明
      </v-card-title>

      <v-divider></v-divider>

      <v-card-text class="pa-6">
        <div v-if="isLoading" class="text-center py-10">
          <v-progress-circular indeterminate color="primary" size="48" />
          <div class="mt-4 text-medium-emphasis">載入使用說明中...</div>
        </div>

        <v-alert
          v-else-if="errorMessage"
          type="error"
          variant="tonal"
          border="start"
          class="mb-4"
        >
          {{ errorMessage }}
        </v-alert>

        <article v-else class="markdown-preview" v-html="renderedHtml"></article>
      </v-card-text>
    </v-card>
  </v-container>
</template>

<style scoped>
.markdown-preview {
  line-height: 1.8;
  color: rgb(var(--v-theme-on-surface));
}

.markdown-preview :deep(h1),
.markdown-preview :deep(h2),
.markdown-preview :deep(h3),
.markdown-preview :deep(h4),
.markdown-preview :deep(h5),
.markdown-preview :deep(h6) {
  margin-top: 1.5rem;
  margin-bottom: 0.7rem;
  font-weight: 800;
}

.markdown-preview :deep(h1) {
  font-size: 1.75rem;
  border-bottom: 2px solid rgba(var(--v-theme-primary), 0.12);
  padding-bottom: 0.4rem;
}

.markdown-preview :deep(h2) {
  font-size: 1.35rem;
}

.markdown-preview :deep(p) {
  margin: 0.7rem 0;
}

.markdown-preview :deep(ul),
.markdown-preview :deep(ol) {
  padding-left: 1.4rem;
  margin: 0.6rem 0;
}

.markdown-preview :deep(li) {
  margin: 0.2rem 0;
}

.markdown-preview :deep(a) {
  color: rgb(var(--v-theme-secondary));
  text-decoration: underline;
}

.markdown-preview :deep(pre) {
  background: rgba(var(--v-theme-surface-variant), 0.6);
  padding: 0.9rem;
  border-radius: 8px;
  overflow-x: auto;
}

.markdown-preview :deep(code) {
  font-family: "Noto Sans Mono CJK TC", "SFMono-Regular", Consolas, monospace;
}

.markdown-preview :deep(img) {
  display: block;
  max-width: 100%;
  height: auto;
  border-radius: 10px;
  margin: 0.8rem auto;
  box-shadow: 0 6px 18px rgba(0, 0, 0, 0.08);
}
</style>