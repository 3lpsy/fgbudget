// tests/vectors/import.json: upstream's own answers for import reconciliation.
// Usage: node gen-import.mjs <scratch data dir> <upstream clone> <out.json>
import fs from 'node:fs';
import { register } from 'node:module';
import { open, log, stored as storedItems } from './lib.mjs';
import { scenarios } from './import-scenarios.mjs';

const [dir, upstream, outFile] = process.argv.slice(2);
register('./ts-hook.mjs', import.meta.url);
const { title } = await import(`${upstream}/packages/loot-core/src/server/accounts/title/index.ts`);

// 1. Payee name casing: upstream's `title` module, imported unmodified.
const names = [
  'CORNER SHOP 12', 'corner shop', 'the old mill', 'bread and butter', 'fish & chips of the sea', 'a to z supplies',
  "mcgregor's bakery", 'o’brien’s pub', "rock 'n' roll diner", 'self-service laundry', 'north-west gas',
  'shop (downtown)', 'shop ( downtown )', '(annex) store', ' (annex) store', 'what? yes! no. maybe; so: ok', 'a.b.c. holdings',
  'say "hello" now', 'dr. smith', 'e.on energy', 'acme inc.', 'ACME, INC', 'pay*pal transfer', 'amzn mktp us*2k4', 'sq *coffee cart',
  'café étoile', 'ÉCOLE SUPÉRIEURE', 'straße 12', 'ŉ shop', 'ǆemal market', 'ελληνικά τρόφιμα', 'московский рынок', '東京 market', '東a 京b', '한국 shop',
  'api gateway', 'github sponsors', 'github.com', 'my githubs', 'js weekly', 'next.js conf', 'nextxjs', 'node.js foundation', 'https service', 'http and https',
  'wordpress.com', 'javascript weekly', 'typescript', 'ci/cd tools', 'cli', 'the cli', 'url', 'dns made easy', 'css-tricks', 'jsx', 'cdn77', 'html5 up',
  '  padded  name  ', 'tab\tseparated', 'line\nbreak', 'x', '', '123 main st', '7-eleven', '3m company', 'up and down', 'UP', 'over the top', 'in-n-out',
  'for', 'For Sale', 'rent for may', '-dash start', '. dot start', ': colon', 'a: b', 'a :b', 'a . b', 'one.two', 'one. two', 'one .two',
  'smile 🙂 shop', '🙂shop', 'naïve via ferry', 'per diem', 'save on foods', 'plus one', 'round table', 'like new', 'via rail',
];
const titles = names.map(name => ({ name, title: title(name) }));

// 2. Tie order: V8's sort with upstream's comparator, on candidate distances in days.
let seed = 7;
const random = n => { seed = (seed * 1103515245 + 12345) % 2147483648; return seed % n; };
const sorts = [[], [0], [3, 3], [1, 2], [2, 1], [0, 0, 0], [7, 0, 7], [1, 1, 2, 2, 0, 0], [5, 4, 3, 2, 1, 0], [0, 1, 2, 3, 4, 5], [2, 2, 1, 1, 0, 0, 3, 3]];
for (let n = 2; n <= 63; n += n < 12 ? 1 : 9) for (let k = 0; k < 3; k++) sorts.push(Array.from({ length: n }, () => random(k === 0 ? 2 : 8)));
const sortCases = sorts.map(distances => ({
  distances,
  order: distances.map((d, i) => [d, i]).sort((a, b) => (a[0] > b[0] ? 1 : -1)).map(([, i]) => i),
}));

// 3. Reconciliation: the released client's `transactions-import` handler on an offline budget.
const { api, db, send } = await open(dir, 'import');
const group = await api.createCategoryGroup({ name: 'Usual' });
const cat = { food: await api.createCategory({ name: 'Food', group_id: group }), fuel: await api.createCategory({ name: 'Fuel', group_id: group }) };
const payee = { corner: await api.createPayee({ name: 'Corner Shop' }), kwik: await api.createPayee({ name: 'Kwik Mart' }), old: await api.createPayee({ name: 'Old Bakery' }), bakery: await api.createPayee({ name: 'New Bakery' }) };
await api.mergePayees(payee.bakery, [payee.old]);
const labels = new Map([...Object.entries(cat).map(([k, v]) => [v, `cat-${k}`]), ...Object.entries(payee).map(([k, v]) => [v, `payee-${k}`])]);
const ref = v => (typeof v === 'string' && v.startsWith('@') ? ({ ...cat, ...payee })[v.slice(1)] : v);
const refs = o => Object.fromEntries(Object.entries(o).map(([k, v]) => [k, Array.isArray(v) ? v.map(refs) : ref(v)]));
const day = n => { const s = String(n); return `${s.slice(0, 4)}-${s.slice(4, 6)}-${s.slice(6)}`; };
const payeeRows = () => db.all('SELECT id, name, tombstone FROM payees WHERE transfer_acct IS NULL ORDER BY name, id');

const out = [];
for (const [n, sc] of scenarios.entries()) {
  const account = await api.createAccount({ name: `Account ${n}` }, 0);
  labels.set(account, 'account');
  const local = new Map();
  const label = id => labels.get(id) ?? local.get(id) ?? id;
  for (const row of sc.existing ?? []) {
    const { deleted, children, ...fields } = refs(row);
    const id = `s${n}-${row.id}`;
    await db.insertTransaction({ account, cleared: false, ...fields, id, ...(children ? { is_parent: true } : {}) });
    for (const [i, c] of (children ?? []).entries()) {
      await db.insertTransaction({ account, date: fields.date, cleared: fields.cleared ?? false, ...refs(c), id: `${id}-c${i + 1}`, is_child: true, parent_id: id, sort_order: (fields.sort_order ?? 0) - i - 1 });
    }
    if (deleted) await db.deleteTransaction({ id });
  }
  if (sc.preference !== undefined) await db.insert('preferences', { id: `sync-reimport-deleted-${account}`, value: sc.preference });
  const ruleIds = [];
  for (const [i, r] of (sc.rules ?? []).entries()) {
    const id = `s${n}-rule-${i}`;
    await db.insert('rules', { id, stage: r.stage ?? null, conditions_op: 'and', conditions: storedItems(r.conditions.map(refs)), actions: storedItems(r.actions.map(refs)) });
    ruleIds.push(id);
  }

  const view = r => ({
    id: r.id, date: day(r.date), amount: r.amount, payee: r.payee, category: r.category, notes: r.notes, imported_id: r.imported_id,
    imported_payee: r.imported_payee, cleared: r.cleared === 1, reconciled: r.reconciled === 1, is_parent: r.is_parent === 1, is_child: r.is_child === 1,
    tombstone: r.tombstone === 1, raw_synced_data: r.raw_synced_data,
  });
  const live = await db.all('SELECT * FROM v_transactions WHERE account = ?', [account]);
  const dead = await db.all('SELECT * FROM v_transactions_internal WHERE account = ? AND tombstone = 1', [account]);
  const existing = [...live, ...dead].map(r => ({ ...view(r), children: live.filter(c => c.parent_id === r.id).map(c => c.id) }));
  const payeesBefore = await payeeRows();
  const rules = await db.all("SELECT id, stage, conditions_op, conditions, actions FROM rules WHERE tombstone = 0 AND id LIKE ? ORDER BY id", [`s${n}-%`]);

  const incoming = sc.incoming.map((row, i) => ({ ...refs(row), sort_order: 1000 + i }));
  const clone = () => JSON.parse(JSON.stringify(incoming));
  const opts = sc.opts ?? {};
  const preview = await send('transactions-import', { accountId: account, transactions: clone(), isPreview: true, opts });
  const real = await send('transactions-import', { accountId: account, transactions: clone(), isPreview: false, opts });
  if (preview.errors.length || real.errors.length) throw new Error(`${sc.name}: ${JSON.stringify(real.errors)}`);

  const after = await db.all('SELECT * FROM v_transactions_internal WHERE account = ?', [account]);
  const payeesAfter = await payeeRows();
  const created = payeesAfter.filter(p => !payeesBefore.some(b => b.id === p.id));
  created.forEach(p => labels.set(p.id, `payee:${p.name}`));
  const stored = r => ({ ...view(r), payee: r.payee && label(r.payee), category: r.category && label(r.category) });
  const expected = incoming.map((row, i) => {
    const seen = preview.updatedPreview.find(e => e.transaction.sort_order === row.sort_order);
    if (seen?.tombstone) return { kind: 'dropped' };
    if (seen?.ignored) return { kind: 'ignored' };
    if (seen) return { kind: 'update', id: seen.existing.id, after: stored(after.find(r => r.id === seen.existing.id)) };
    const added = after.find(r => r.sort_order === row.sort_order && r.is_child === 0 && real.added.includes(r.id));
    if (!added) throw new Error(`${sc.name}: row ${i} is neither matched nor added`);
    const { id: _id, ...parent } = stored(added);
    const children = after.filter(r => r.parent_id === added.id).sort((a, b) => b.sort_order - a.sort_order)
      .map(r => { const { id: _i, ...c } = stored(r); return { ...c, sort_order: r.sort_order }; });
    return { kind: 'add', after: { ...parent, error: added.error ? JSON.parse(added.error).difference : null }, children };
  });
  const updatedChildren = real.updated.filter(id => !expected.some(e => e.id === id))
    .map(id => { const r = after.find(a => a.id === id); return { id, cleared: r.cleared === 1, date: day(r.date) }; });
  const relabel = v => JSON.parse(JSON.stringify(v), (k, x) => (typeof x === 'string' ? label(x) : x));
  out.push({
    name: sc.name, options: { default_cleared: opts.defaultCleared ?? true, reimport_deleted: opts.reimportDeleted ?? (sc.preference ?? 'true') === 'true', title_case: (opts.payeeNameNormalization ?? 'title-case') === 'title-case' },
    payees: relabel(payeesBefore.map(p => ({ id: p.id, name: p.name, deleted: p.tombstone === 1 }))),
    rules: rules.map(r => ({ ...r, conditions: JSON.stringify(relabel(JSON.parse(r.conditions))), actions: JSON.stringify(relabel(JSON.parse(r.actions))) })),
    existing: relabel(existing), incoming: relabel(incoming), expected: relabel(expected),
    updated_children: updatedChildren, created_payees: created.map(p => p.name),
  });
  for (const id of ruleIds) await db.delete_('rules', id);
}
await api.shutdown();
fs.writeFileSync(outFile, JSON.stringify({ titles, sorts: sortCases, reconcile: out }));
log(`titles ${titles.length}, sorts ${sortCases.length}, scenarios ${out.length}`);
