// Shiki themes for config, in the site's inks: herb green on the
// blush tint by day, pale on the night page. Block kinds bold, names
// plain, comments quiet; the tomato red marks only the live values
// inside {{ }}, the part that changes on its own.
const theme = (name, type, c) => ({
  name,
  type,
  colors: { 'editor.background': c.bg, 'editor.foreground': c.fg },
  tokenColors: [
    { settings: { foreground: c.fg } },
    { scope: ['comment'], settings: { foreground: c.muted, fontStyle: 'italic' } },
    { scope: ['entity.name.tag', 'keyword.control', 'storage.type', 'support.type'], settings: { foreground: c.fg, fontStyle: 'bold' } },
    { scope: ['entity.name.function', 'variable.parameter'], settings: { foreground: c.name } },
    { scope: ['variable.other.property.paneld', 'entity.other.attribute-name'], settings: { foreground: c.key } },
    { scope: ['meta.embedded.expression', 'variable.other.property.cel', 'variable.language.cel', 'keyword.operator.cel', 'punctuation.section.embedded'], settings: { foreground: c.expr } },
    { scope: ['string', 'constant'], settings: { foreground: c.fg } },
    { scope: ['keyword.operator.assignment', 'punctuation'], settings: { foreground: c.muted } },
  ],
});

export const dayTheme = theme('paneld-day', 'light', { bg: '#fbece6', fg: '#17301f', muted: '#5b6a5f', key: '#2f5a3c', name: '#17301f', expr: '#b0361a' });
export const nightTheme = theme('paneld-night', 'dark', { bg: '#183024', fg: '#edf3ee', muted: '#a3b5a8', key: '#bfe0c8', name: '#edf3ee', expr: '#ffa58a' });
