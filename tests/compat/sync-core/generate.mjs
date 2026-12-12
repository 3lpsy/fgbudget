import { UP } from './hooks.mjs';
import fs from 'node:fs';
import { BASE, LOCAL, scenarios } from './scenarios.mjs';

const sync = await import('#server/sync'); sync.setSyncingMode('offline');
const crdt = await import('@actual-app/crdt');
const sqlite = await import('#platform/server/sqlite');
const db = await import('#server/db');
const prefs = await import('#server/prefs');
const { deserializeValue, deserializeValueSafe } = await import(UP + '/loot-core/src/server/sync/serialization.ts');
const { quoteSqlId } = await import(UP + '/loot-core/src/server/sync/utils.ts');
const { Timestamp } = crdt;

const schema = JSON.parse(fs.readFileSync(process.argv[2], 'utf8')).fresh.sqlite_master;
function freshDb() {
  const d = sqlite.openDatabase(':memory:');
  for (const type of ['table', 'index', 'view'])
    for (const e of schema) if (e.type === type && e.sql && !e.name.startsWith('sqlite_')) d.exec(e.sql);
  return d;
}

let now = BASE;
Date.now = () => now;

const tag = v => (typeof v === 'number' && !Number.isFinite(v) ? { nonfinite: String(v) } : v);
function rowOf(d, table, id) {
  let cols;
  try { cols = d.prepare(`SELECT name FROM pragma_table_info(?)`).all(table).map(c => c.name); } catch { return undefined; }
  if (!cols.includes('id')) return undefined;
  const isTable = d.prepare(`SELECT name FROM sqlite_master WHERE type='table' AND name = ? COLLATE NOCASE`).get(table);
  if (!isTable) return undefined;
  const out = {};
  let found = false;
  for (const c of cols) {
    const r = d.prepare(`SELECT typeof(${quoteSqlId(c)}) AS t, ${quoteSqlId(c)} AS v FROM ${quoteSqlId(table)} WHERE id = ?`).get(id);
    if (!r) return null;
    found = true;
    out[c] = [r.t, tag(r.v)];
  }
  return found ? out : null;
}

async function run(s) {
  const d = freshDb();
  db.setDatabase(d);
  const clock = crdt.makeClock(new Timestamp(0, 0, LOCAL));
  crdt.setClock(clock);
  d.prepare('INSERT INTO messages_clock (id, clock) VALUES (?, ?)').run(1, crdt.serializeClock(clock));
  const touched = [];
  const touch = (t, id) => { if (!touched.some(x => x[0] === t && x[1] === id)) touched.push([t, id]); };
  const steps = [];
  for (const step of s.steps) {
    now = step.now;
    prefs.saved.length = 0;
    const out = {};
    const before = new Set(d.prepare('SELECT timestamp FROM messages_crdt').all().map(r => r.timestamp));
    if (step.kind === 'receive') {
      const msgs = step.messages.map(x => ({ ...x, timestamp: Timestamp.parse(x.timestamp), value: deserializeValueSafe(x.value) }));
      step.messages.forEach(x => touch(x.dataset, x.row));
      if (step.without_recv) {
        let threw = null;
        try { await sync.receiveMessages(msgs); } catch (e) { threw = e.reason || e.message; }
        if (threw !== 'clock-drift') throw new Error('expected clock-drift, got ' + threw);
        out.upstream_receive_error = threw;
        await sync.applyMessages(msgs, true);
      } else {
        const returned = await sync.receiveMessages(msgs);
        out.returned = returned.length;
      }
    } else {
      for (const c of step.changes) {
        if (c.op === 'pref') {
          // prefs.savePrefs: budgetName travels as one prefs message.
          await sync.sendMessages([{ dataset: 'prefs', row: c.key, column: 'value', value: deserializeValue(c.value), timestamp: Timestamp.send() }]);
          continue;
        }
        touch(c.table, c.id);
        if (c.op === 'delete') { await db.delete_(c.table, c.id); continue; }
        const row = { id: c.id };
        for (const [k, v] of c.columns) row[k] = deserializeValue(v);
        await (c.op === 'insert' ? db.insert(c.table, row) : db.update(c.table, row));
      }
      out.messages = d.prepare('SELECT timestamp, dataset, row, column, value FROM messages_crdt ORDER BY timestamp').all().filter(r => !before.has(r.timestamp));
    }
    out.prefs = Object.assign({}, ...prefs.saved);
    out.clock_timestamp = JSON.parse(d.prepare('SELECT clock FROM messages_clock WHERE id = 1').get().clock).timestamp;
    if (crdt.getClock().timestamp.toString() !== out.clock_timestamp && !step.without_recv) throw new Error('memory and stored clock differ');
    steps.push({ ...step, after: out });
  }
  const rows = {};
  touched.sort((a, b) => (a.join('\0') < b.join('\0') ? -1 : 1));
  for (const [t, id] of touched) {
    const r = rowOf(d, t, id);
    if (r === undefined) continue;
    // SQLite matches identifiers without regard to ASCII case; rows are keyed by the real name.
    (rows[t.toLowerCase()] ||= {})[id] = r;
  }
  const expect = {
    rows,
    messages_crdt: d.prepare('SELECT timestamp, dataset, row, column, value, typeof(value) AS value_type FROM messages_crdt ORDER BY timestamp').all(),
    messages_pending: d.prepare('SELECT dataset, row, column, timestamp, value FROM messages_pending ORDER BY dataset, row, column').all(),
    clock: d.prepare('SELECT clock FROM messages_clock WHERE id = 1').get().clock,
    tables: d.prepare("SELECT count(*) AS n FROM sqlite_master WHERE type = 'table'").get().n,
  };
  if (d.prepare('SELECT count(*) AS n FROM messages_clock').get().n !== 1) throw new Error('clock rows');
  sqlite.closeDatabase(d);
  const { steps: _, ...head } = s;
  return { ...head, steps, expect };
}

const out = [];
for (const s of scenarios) out.push(await run(s));
const doc = {
  source: `actualbudget/actual v26.10.0: receiveMessages, applyMessages and sendMessages of packages/loot-core/src/server/sync/index.ts with @actual-app/crdt, through upstream's better-sqlite3 backend, under node ${process.version}`,
  notes: 'Every expectation was computed by upstream code; nothing is hand-derived. Each scenario starts from the migrated schema of budget_schema.json with a clock at time 0 on node `node`. A step sets wall time `now`, then either receives messages (receiveMessages: one recv of the latest timestamp, then applyMessages with deferral) or emits local changes (insert, update and delete as db/index.ts builds them, a pref as prefs.savePrefs does, each through sendMessages). without_recv marks a batch upstream refuses with clock-drift; its expectation comes from applyMessages alone and the clock keeps its time. Values are encoded strings. rows is table -> id -> row for every row a message or change names in a table with an id column; a row is column -> [typeof, value], a number that is not finite is {\"nonfinite\": text}, and null is a row that does not exist. returned is how many messages receiveMessages reports: every one but exact duplicates and deferred ones. messages_crdt is ordered by timestamp, messages_pending by cell. clock is the text of messages_clock. same_state_as names a scenario whose rows, log and trie this one must equal. The harness (tests/compat/sync-core) stands in for the modules around the sync path: #server/db as thin calls into upstream sqlite backend, prefs, sheet, undo, mutators, platform.',
  node: LOCAL,
  scenarios: out,
};
// same_state_as must hold in upstream itself before it is asked of anyone else.
for (const s of out) {
  if (!s.same_state_as) continue;
  const o = out.find(x => x.name === s.same_state_as);
  const pick = x => JSON.stringify([x.expect.rows, x.expect.messages_crdt, x.expect.messages_pending, JSON.parse(x.expect.clock).merkle]);
  if (pick(o) !== pick(s)) { const a=JSON.parse(pick(o)), b=JSON.parse(pick(s)); ["rows","crdt","pending","merkle"].forEach((k,i)=>{ if (JSON.stringify(a[i])!==JSON.stringify(b[i])) { console.log(s.name, "differs in", k); if(k==="rows") for (const t in a[0]) for (const id in a[0][t]) for (const c in (a[0][t][id]||{})) if (JSON.stringify(a[0][t][id][c])!==JSON.stringify(b[0][t][id]?.[c])) console.log(t,id,c,a[0][t][id][c],b[0][t][id]?.[c]); } }); process.exitCode=3; }
}
fs.writeFileSync(process.argv[3], JSON.stringify(doc, null, 1) + '\n');
console.log(out.length, 'scenarios;', out.reduce((n, s) => n + s.steps.length, 0), 'steps;', out.reduce((n, s) => n + s.expect.messages_crdt.length, 0), 'logged messages');
