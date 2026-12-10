import type { APIRoute } from 'astro';
import { allDocs, docUrl, formatDate, homeUrl } from '../lib/docs';

// Every page, with the docs' last change from their front matter.
export const GET: APIRoute = async ({ site }) => {
  const abs = (path: string) => new URL(path, site).href;
  const docs = await allDocs();
  const urls = [
    `  <url><loc>${abs(homeUrl())}</loc></url>`,
    ...docs.map((d) => `  <url><loc>${abs(docUrl(d.id))}</loc><lastmod>${formatDate(d.data.updated ?? d.data.date)}</lastmod></url>`),
  ];
  const body = `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${urls.join('\n')}\n</urlset>\n`;
  return new Response(body, { headers: { 'Content-Type': 'application/xml; charset=utf-8' } });
};
