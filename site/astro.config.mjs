// @ts-check
import { readFileSync } from 'node:fs';
import { defineConfig } from 'astro/config';
import { satteri } from '@astrojs/markdown-satteri';
import { blueprintTheme, paperTheme } from './src/lib/patent-theme.mjs';

// The config language, from the editor grammar: ```paneld fences.
const paneld = JSON.parse(readFileSync(new URL('../editors/vscode/syntaxes/paneld.tmLanguage.json', import.meta.url), 'utf8'));

// The site builds the landing page and the Markdown pages in ../docs.
// Set SITE (full URL) and BASE (path prefix, e.g. /paneld) when deploying.
export default defineConfig({
  site: process.env.SITE,
  base: process.env.BASE ?? '/',
  trailingSlash: 'always',
  markdown: {
    // Keep the text as written: no curly quotes or typographic dashes.
    processor: satteri({ features: { smartPunctuation: false } }),
    shikiConfig: {
      themes: { light: paperTheme, dark: blueprintTheme },
      defaultColor: false,
      langs: [{ ...paneld, name: 'paneld', aliases: ['conf'] }],
    },
  },
});
