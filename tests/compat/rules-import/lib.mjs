// Shared harness: an offline budget driven through upstream's released API bundle.
import fs from 'node:fs';
import { createRequire } from 'node:module';
import path from 'node:path';

// The pinned client is installed outside the repository, in the working directory.
const api = createRequire(path.join(process.cwd(), 'index.js'))('@actual-app/api');

export const log = console.log;
console.log = () => {}; console.info = () => {}; console.warn = () => {}; console.error = () => {};

export async function open(dir, name) {
  fs.rmSync(dir, { recursive: true, force: true });
  fs.mkdirSync(dir, { recursive: true });
  const internal = await api.init({ dataDir: dir });
  await api.runImport(name, async () => {});
  const budgets = await api.getBudgets();
  await api.loadBudget(budgets[0].id);
  return { api, internal, db: internal.db, send: internal.send };
}

const INTERNAL = { payee: 'description', account: 'acct', imported_payee: 'imported_description' };
// Upstream's toInternalField: the names the rules table stores.
export const stored = items => JSON.stringify(items.map(i => (i && typeof i === 'object' && i.field in INTERNAL) ? { ...i, field: INTERNAL[i.field] } : i));

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/;
// Ids upstream minted during a run become $new<n>, in order of first appearance.
export function placeholders(known) {
  const seen = new Map();
  const walk = v => {
    if (Array.isArray(v)) return v.map(walk);
    if (v && typeof v === 'object') return Object.fromEntries(Object.entries(v).map(([k, x]) => [k, walk(x)]));
    if (typeof v === 'string' && UUID.test(v) && !known.has(v)) {
      if (!seen.has(v)) seen.set(v, `$new${seen.size + 1}`);
      return seen.get(v);
    }
    return v;
  };
  return walk;
}

// The transaction as fgbudget models it: no underscore fields, the split error reduced.
export function shape(t) {
  if (t == null) return t;
  const out = {};
  for (const [k, v] of Object.entries(t)) {
    if (k.startsWith('_')) continue;
    if (k === 'error') { if (v) out.error = { difference: v.difference }; continue; }
    if (k === 'tombstone') { if (v) out.tombstone = true; continue; }
    if (k === 'subtransactions') { if (v && v.length) out.subtransactions = v.map(shape); continue; }
    if ((k === 'is_parent' || k === 'is_child') && !v) continue;
    out[k] = v;
  }
  return out;
}
