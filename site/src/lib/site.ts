// Facts the pages show, read from the repo so they never drift. The
// imports are resolved from this file, wherever the build runs.
import cargo from '../../../Cargo.toml?raw';
import grammar from '../../../editors/vscode/syntaxes/paneld.tmLanguage.json';

export const version = cargo.match(/^version = "(.*)"/m)?.[1] ?? '';
export const repo = 'https://github.com/lapociampi/paneld';
export const releases = `${repo}/releases/latest`;
export const examplesUrl = `${repo}/tree/main/examples`;
export const siteUrl = 'https://lapociampi.github.io/paneld/';

// The config language for <Code>, from the editor grammar.
export const paneld = { ...grammar, name: 'paneld' };
