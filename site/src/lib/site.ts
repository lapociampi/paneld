import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';

// Facts the pages show, read from the repo so they never drift. Paths
// are from site/, where the build runs.
const fromRepo = (path: string) => readFileSync(resolve(process.cwd(), '..', path), 'utf8');
const cargo = fromRepo('Cargo.toml');
export const version = cargo.match(/^version = "(.*)"/m)?.[1] ?? '';
export const repo = 'https://github.com/lapociampi/paneld';
export const releases = `${repo}/releases/latest`;
export const examplesUrl = `${repo}/tree/main/examples`;

// The config language for <Code>, from the editor grammar.
export const paneld = { ...JSON.parse(fromRepo('editors/vscode/syntaxes/paneld.tmLanguage.json')), name: 'paneld' };
