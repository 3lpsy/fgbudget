// Resolve hook: upstream's `#…` aliases, extensionless relative imports, bare deps from the
// compat install, and stand-ins for the modules that reach the app around sync/index.ts.
import { registerHooks, createRequire, isBuiltin } from 'node:module';
import { existsSync } from 'node:fs';
import { pathToFileURL, fileURLToPath } from 'node:url';
import path from 'node:path';

// ACTUAL_SOURCE is a clone of actualbudget/actual at the release tag.
if (!process.env.ACTUAL_SOURCE) throw new Error('set ACTUAL_SOURCE to a clone of actualbudget/actual');
export const UP = path.resolve(process.env.ACTUAL_SOURCE, 'packages');
const LC = UP + '/loot-core/src';
const HERE = path.dirname(fileURLToPath(import.meta.url));
const depRequire = createRequire(path.join(process.cwd(), 'index.js'));

const STUB = name => pathToFileURL(`${HERE}/stubs/${name}.mjs`).href;
const stubs = {
  '#platform/exceptions': 'noop',
  '#platform/server/asyncStorage': 'noop',
  '#platform/server/connection': 'noop',
  '#platform/server/log': 'noop',
  '#platform/server/fs': 'noop',
  '#server/budget/base': 'noop',
  '#server/main-app': 'noop',
  '#server/mutators': 'noop',
  '#server/post': 'noop',
  '#server/prefs': 'prefs',
  '#server/server-config': 'noop',
  '#server/sheet': 'noop',
  '#server/spreadsheet/util': 'noop',
  '#server/undo': 'noop',
  '#server/db': 'db',
  '#shared/normalisation': 'noop',
};
const relStubs = new Set(['./encoder', './reset', './make-test-message', './migrate']);
const real = {
  '@actual-app/crdt': UP + '/crdt/src/index.ts',
  '#platform/server/sqlite': LC + '/platform/server/sqlite/index.electron.ts',
  '#server/sync': LC + '/server/sync/index.ts',
};

function tryFile(base) {
  for (const c of [base, base + '.ts', base + '/index.ts']) {
    if (existsSync(c) && !c.endsWith('/')) {
      try { if (!(await0(c))) continue; } catch {}
      return c;
    }
  }
  return null;
}
import { statSync } from 'node:fs';
function await0(c) { return statSync(c).isFile(); }

registerHooks({
  resolve(spec, ctx, next) {
    const parent = ctx.parentURL || '';
    const fromUpstream = parent.startsWith(pathToFileURL(UP).href);
    if (stubs[spec]) return { url: STUB(stubs[spec]), shortCircuit: true };
    if (real[spec]) return { url: pathToFileURL(real[spec]).href, shortCircuit: true };
    if (fromUpstream && parent.includes('/server/sync/') && relStubs.has(spec))
      return { url: STUB('noop'), shortCircuit: true };
    if (spec.startsWith('#')) {
      const [, group, ...rest] = spec.match(/^#([^/]+)\/(.*)$/);
      const f = tryFile(`${LC}/${group}/${rest}`);
      if (!f) throw new Error('unresolved alias ' + spec);
      return { url: pathToFileURL(f).href, shortCircuit: true };
    }
    if ((spec.startsWith('./') || spec.startsWith('../')) && fromUpstream) {
      const f = tryFile(path.resolve(path.dirname(fileURLToPath(parent)), spec));
      if (!f) throw new Error('unresolved relative ' + spec + ' from ' + parent);
      return { url: pathToFileURL(f).href, shortCircuit: true };
    }
    if (!parent.includes('/node_modules/') && !isBuiltin(spec) && !spec.startsWith('.') && !spec.startsWith('/') && !spec.startsWith('file:')) {
      try {
        return { url: pathToFileURL(depRequire.resolve(spec)).href, shortCircuit: true };
      } catch { /* fall through */ }
    }
    return next(spec, ctx);
  },
});
