// Shiki themes for config: ink on paper (light) and lines on blueprint
// (dark). Block kinds bold, names italic like reference text, values
// plain; the action blue marks only expressions, the live parts.
const theme = (name, type, c) => ({
  name,
  type,
  colors: { 'editor.background': c.bg, 'editor.foreground': c.fg },
  tokenColors: [
    { settings: { foreground: c.fg } },
    { scope: ['comment'], settings: { foreground: c.muted, fontStyle: 'italic' } },
    { scope: ['entity.name.tag', 'keyword.control', 'storage.type', 'support.type'], settings: { foreground: c.fg, fontStyle: 'bold' } },
    { scope: ['entity.name.function', 'variable.parameter'], settings: { foreground: c.fg, fontStyle: 'italic' } },
    { scope: ['variable.other.property.paneld', 'entity.other.attribute-name'], settings: { foreground: c.key } },
    { scope: ['meta.embedded.expression', 'variable.other.property.cel', 'variable.language.cel', 'keyword.operator.cel', 'punctuation.section.embedded'], settings: { foreground: c.expr } },
    { scope: ['string', 'constant'], settings: { foreground: c.fg } },
    { scope: ['keyword.operator.assignment', 'punctuation'], settings: { foreground: c.muted } },
  ],
});

export const paperTheme = theme('paper', 'light', { bg: '#ffffff', fg: '#141414', muted: '#5f5f5a', key: '#141414', expr: '#1747c7' });
export const blueprintTheme = theme('blueprint', 'dark', { bg: '#14386c', fg: '#e6ecff', muted: '#b0c0e4', key: '#e6ecff', expr: '#ffd98a' });
