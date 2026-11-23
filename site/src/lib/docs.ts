import { getCollection, type CollectionEntry } from 'astro:content';
import { docId } from './id';

export type Doc = CollectionEntry<'docs'>;

export function docUrl(id: string): string {
  const base = import.meta.env.BASE_URL.replace(/\/$/, '');
  return id === 'index' ? `${base}/docs/` : `${base}/${id}/`;
}

// The site root: the landing page.
export function homeUrl(): string {
  return import.meta.env.BASE_URL.replace(/\/$/, '') + '/';
}

export async function allDocs(): Promise<Doc[]> {
  const docs = await getCollection('docs');
  return docs.sort((a, b) => a.data.order - b.data.order);
}

// The docs link to each other with relative .md paths, which work on
// GitHub. Rewrite them to the page URLs of this site.
export function rewriteLinks(html: string, doc: Doc): string {
  const source = (doc.filePath ?? '').replace(/^.*?docs\//, '');
  const dir = source.includes('/') ? source.slice(0, source.lastIndexOf('/')) : '';
  return html.replace(/href="([^"#:]+\.md)(#[^"]*)?"/g, (_, target: string, hash = '') => {
    const parts = (dir ? `${dir}/${target}` : target).split('/');
    const path: string[] = [];
    for (const part of parts) {
      if (part === '..') path.pop();
      else if (part !== '.') path.push(part);
    }
    return `href="${docUrl(docId(path.join('/')))}${hash}"`;
  });
}

export function formatDate(date: Date): string {
  return date.toISOString().slice(0, 10);
}

// Links into the design records, which the site leaves out (see
// content.config.ts), and the words around them.
const RECORD = String.raw`<a href="[^"]*(?:decisions|open-questions)[^"]*">[^<]*</a>`;

// Drop the references to the design records from a page: a table row
// that links to them in its first cell, a "(see ...)" aside, a "Details: ..." sentence or paragraph, an
// item in a list of links. What is left reads as before without them.
export function dropRecords(html: string): string {
  const rec = RECORD;
  return html
    .replace(new RegExp(String.raw`<tr>\s*<td>${rec}</td>(?:(?!</tr>).)*?</tr>\s*`, 'gs'), '')
    .replace(new RegExp(String.raw`\s*\(${rec}(?:,\s*${rec})*\)`, 'g'), '')
    .replace(new RegExp(String.raw`,\s*${rec}`, 'g'), '')
    .replace(new RegExp(String.raw`${rec},\s*`, 'g'), '')
    .replace(new RegExp(String.raw`[;:]\s*${rec}(?=\))`, 'g'), '')
    .replace(new RegExp(String.raw`;\s*[^;.<]*\s${rec}(?=\.)`, 'g'), '')
    .replace(new RegExp(String.raw`\s*(?:Details|Why):\s*${rec}\.?`, 'g'), '')
    .replace(new RegExp(String.raw`<p>${rec}\.</p>\s*`, 'g'), '')
    .replace(new RegExp(String.raw`;\s*the decisions behind them in ${rec}`, 'g'), '');
}
