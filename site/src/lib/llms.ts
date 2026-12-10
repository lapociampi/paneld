import { allDocs, docUrl, homeUrl } from './docs';
import { examplesUrl, repo } from './site';

// The site as plain text for AI assistants (llmstxt.org): a summary
// with links, or with every doc page in full.
const RECORDS = /\[([^\]]*)\]\([^)]*(?:decisions\/|open-questions)[^)]*\)/g;

export async function llms(site: URL | undefined, full: boolean): Promise<Response> {
  const abs = (path: string) => new URL(path, site).href;
  const docs = await allDocs();
  const name = (id: string, title: string) => (id === 'index' ? 'Overview' : title);
  const head = `# paneld\n\n> A fast, tiny touch panel you set up with plain config files. One static program for Linux (arm64, x86_64), no browser: about 3.5 MB on disk and 6 MB of memory on a Raspberry Pi 3B+. Every integration is a shell command.\n\n`;
  const body = full
    ? docs.map((d) => `## ${name(d.id, d.data.title)}\n\nSource: ${abs(docUrl(d.id))}\n\n${(d.body ?? '').replace(RECORDS, '$1').trim()}\n`).join('\n')
    : `## Docs\n\n${docs.map((d) => `- [${name(d.id, d.data.title)}](${abs(docUrl(d.id))}): ${d.data.description}`).join('\n')}\n\n## Optional\n\n- [Source and releases](${repo})\n- [Example configs](${examplesUrl})\n- [All docs in one file](${abs(`${homeUrl()}llms-full.txt`)})\n`;
  return new Response(head + body, { headers: { 'Content-Type': 'text/plain; charset=utf-8' } });
}
