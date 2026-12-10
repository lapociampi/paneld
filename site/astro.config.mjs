// @ts-check
import { readFileSync } from 'node:fs';
import { defineConfig } from 'astro/config';
import { satteri } from '@astrojs/markdown-satteri';
import { dayTheme, nightTheme } from './src/lib/code-theme.mjs';

// The config language, from the editor grammar: ```paneld fences.
const paneld = JSON.parse(readFileSync(new URL('../editors/vscode/syntaxes/paneld.tmLanguage.json', import.meta.url), 'utf8'));

// The site builds the landing page and the Markdown pages in ../docs.
// BASE (path prefix, e.g. /paneld) is set when deploying; SITE defaults
// to GitHub Pages so canonical and social URLs are always absolute.
export default defineConfig({
  site: process.env.SITE ?? 'https://lapociampi.github.io',
  base: process.env.BASE ?? '/',
  trailingSlash: 'always',
  markdown: {
    // Keep the text as written: no curly quotes or typographic dashes.
    processor: satteri({ features: { smartPunctuation: false } }),
    shikiConfig: {
      themes: { light: dayTheme, dark: nightTheme },
      defaultColor: false,
      langs: [{ ...paneld, name: 'paneld', aliases: ['conf'] }],
    },
  },
});
