// Runs each scenario of scenarios.js through upstream's headless client and writes the rows it
// leaves (changes.json) and what it reads back from a scripted budget (queries.json).
// Run from a directory whose node_modules holds @actual-app/api (see README.md).
'use strict';

const clock = require('./clock.js');

const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { createRequire } = require('node:module');

const requireFromCwd = createRequire(path.join(process.cwd(), 'index.js'));
const api = requireFromCwd('@actual-app/api');
const apiVersion = JSON.parse(
  fs.readFileSync(path.join(process.cwd(), 'node_modules/@actual-app/api/package.json'), 'utf8'),
).version;
const { SEEDS, makeOps } = require('./ops.js');
const { changes, queries } = require('./scenarios.js');
const { readBack } = require('./readback.js');

const UUID = /[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}/gi;
const SEEDED = new Set(Object.values(SEEDS));
// Every table a step can touch, dumped whole.
const TABLES = [
  'accounts',
  'payees',
  'payee_mapping',
  'category_groups',
  'categories',
  'category_mapping',
  'transactions',
  'zero_budgets',
  'zero_budget_months',
  'notes',
  'rules',
];
const slug = name => name.toLowerCase().replace(/[^a-z0-9]+/g, '-');

// Random ids become the labels scenarios use, so a rerun writes the same bytes.
class Labels {
  constructor() {
    this.byId = new Map();
    this.byLabel = new Map(Object.entries(SEEDS));
  }
  set(id, label) {
    if (!label) throw new Error('a step created a row and has no key for it');
    if (this.byLabel.has(label)) throw new Error(`duplicate label ${label}`);
    this.byLabel.set(label, id);
    this.byId.set(id, label);
  }
  id(label) {
    if (!this.byLabel.has(label)) throw new Error(`unknown label ${label}`);
    return this.byLabel.get(label);
  }
  // Seeded ids are the same in every budget and stay as they are.
  apply(value) {
    const text = JSON.stringify(value).replace(UUID, id => {
      if (this.byId.has(id)) return this.byId.get(id);
      if (SEEDED.has(id)) return id;
      throw new Error(`unlabelled id ${id}`);
    });
    return JSON.parse(text);
  }
}

const idsOf = (lib, table) =>
  new Set(lib.db.runQuery(`SELECT id FROM ${table}`, [], true).map(row => row.id));

// Names the rows a step created. The Rust tests label their own rows by the same rules.
function labelNew(lib, labels, step, before) {
  const fresh = table =>
    lib.db.runQuery(`SELECT * FROM ${table} ORDER BY rowid`, [], true).filter(row => !before[table].has(row.id));
  for (const table of ['accounts', 'category_groups', 'categories', 'rules']) {
    for (const row of fresh(table)) labels.set(row.id, step.key);
  }
  for (const payee of fresh('payees')) {
    if (payee.transfer_acct) labels.set(payee.id, `${labels.byId.get(payee.transfer_acct)}:payee`);
    else if (step.op === 'payee-create') labels.set(payee.id, step.key);
    else labels.set(payee.id, `payee:${slug(payee.name)}`);
  }
  const txns = fresh('transactions');
  const isCreate = step.op === 'account-create';
  const mainAccount = isCreate ? labels.id(step.key) : step.account && labels.id(step.account);
  const mains = txns.filter(t => t.isChild === 0 && t.acct === mainAccount && step.op !== 'txn-split');
  if (mains.length > 1) throw new Error(`${step.op}: ${mains.length} new transactions in the account`);
  for (const main of mains) labels.set(main.id, isCreate ? `${step.key}:start` : step.key);
  const partKeys = (step.parts || []).filter(p => !p.existing).map(p => p.key);
  const children = txns.filter(t => t.isChild === 1);
  if (children.length !== partKeys.length) throw new Error(`${step.op}: ${children.length} new parts`);
  children.forEach((child, index) => labels.set(child.id, partKeys[index]));
  let rest = txns.filter(t => !labels.byId.has(t.id));
  while (rest.length > 0) {
    const named = rest.filter(t => labels.byId.has(t.transferred_id));
    if (named.length === 0) throw new Error(`${step.op}: new transactions with no label`);
    for (const t of named) labels.set(t.id, `${labels.byId.get(t.transferred_id)}~`);
    rest = rest.filter(t => !labels.byId.has(t.id));
  }
}

async function runSteps(lib, scenario, labels) {
  const ops = makeOps(api, lib, label => labels.id(label));
  const steps = [];
  for (const [index, step] of scenario.steps.entries()) {
    if (!ops[step.op]) throw new Error(`${scenario.name}: unknown step ${step.op}`);
    const before = Object.fromEntries(
      ['accounts', 'category_groups', 'categories', 'rules', 'payees', 'transactions'].map(t => [t, idsOf(lib, t)]),
    );
    clock.setStep(index);
    try {
      // The budget page asks for the bounds whenever it is shown, which is what makes the
      // client build the months before a newly entered earliest transaction.
      await lib.send('get-budget-bounds');
      await ops[step.op]({ ...step, today: clock.TODAY });
    } catch (error) {
      throw new Error(`${scenario.name} step ${index} (${step.op}): ${error.stack || JSON.stringify(error)}`);
    }
    labelNew(lib, labels, step, before);
    steps.push(stored(lib, labels, step));
  }
  return steps;
}

// A rule step also carries the JSON text the client stored, which is what the server's
// builder takes: it never serializes conditions itself.
function stored(lib, labels, step) {
  if (step.op !== 'rule-create' && step.op !== 'rule-update') return step;
  const id = labels.id(step.op === 'rule-create' ? step.key : step.rule);
  const [row] = lib.db.runQuery('SELECT conditions, actions FROM rules WHERE id = ?', [id], true);
  return { ...step, stored: { conditions: row.conditions, actions: row.actions } };
}

function dump(lib, labels) {
  const rows = {};
  for (const table of TABLES) {
    const all = labels.apply(lib.db.runQuery(`SELECT * FROM ${table}`, [], true));
    rows[table] = all.sort((a, b) => (a.id < b.id ? -1 : a.id > b.id ? 1 : 0));
  }
  return rows;
}

async function newBudget(lib, name) {
  clock.setStep(0);
  // Budget months the client builds after a first transaction compute on a timer; let them
  // finish before the database under them closes.
  await new Promise(resolve => setTimeout(resolve, 100));
  await lib.send('close-budget');
  // The app's own "new file": the bundled default database, migrated, then loaded.
  const result = await lib.send('create-budget', { budgetName: name, avoidUpload: true });
  if (result && result.error) throw new Error(`create-budget: ${result.error}`);
}

async function runChange(lib, scenario) {
  await newBudget(lib, scenario.name);
  const labels = new Labels();
  const steps = await runSteps(lib, scenario, labels);
  const out = { name: scenario.name, covers: scenario.covers, steps, rows: dump(lib, labels) };
  if (scenario.steps.some(step => step.op === 'budget-name')) {
    out.budget_name = (await lib.send('load-prefs')).budgetName;
  }
  return out;
}

async function runQuery(lib, scenario) {
  await newBudget(lib, scenario.name);
  const labels = new Labels();
  const steps = await runSteps(lib, scenario, labels);
  const read = labels.apply(await readBack(api, lib, scenario));
  // Lists the client returns in id order are put in label order.
  read.uncategorized.ids.sort();
  const by = (a, b) => a.month - b.month || (a.category < b.category ? -1 : 1);
  read.category_month_sums.sort(by);
  return { name: scenario.name, covers: scenario.covers, steps, rows: dump(lib, labels), ...read };
}

const line = value => JSON.stringify(value);
const list = (items, pad) =>
  items.length === 0 ? '[]' : `[\n${items.map(i => pad + line(i)).join(',\n')}\n${pad.slice(1)}]`;
const object = (entries, pad, each) =>
  `{\n${entries.map(([k, v]) => `${pad}${line(k)}: ${each(k, v)}`).join(',\n')}\n${pad.slice(1)}}`;

// One step and one row per line: readable diffs without a line per value.
function render(doc) {
  const section = (key, value) => {
    if (key === 'steps') return list(value, '     ');
    if (key === 'rows') return object(Object.entries(value), '     ', (_, rows) => list(rows, '      '));
    if (Array.isArray(value)) return list(value, '     ');
    return line(value);
  };
  const scenario = s => `  ${object(Object.entries(s), '   ', section).replace(/\n\}$/, '\n  }')}`;
  const head = Object.entries(doc)
    .filter(([key]) => key !== 'scenarios')
    .map(([key, value]) => ` ${line(key)}: ${line(value)},\n`)
    .join('');
  return `{\n${head} "scenarios": [\n${doc.scenarios.map(scenario).join(',\n')}\n ]\n}\n`;
}

async function main() {
  // The client logs to stdout, so the vectors go to named files.
  const [changesFile, queriesFile] = process.argv.slice(2);
  if (!changesFile || !queriesFile) throw new Error('usage: node generate.js <changes.json> <queries.json>');
  const dataDir = fs.mkdtempSync(path.join(os.tmpdir(), 'fgbudget-changes-'));
  const lib = await api.init({ dataDir });
  const done = { changes: [], queries: [] };
  try {
    for (const scenario of changes) done.changes.push(await runChange(lib, scenario));
    for (const scenario of queries) done.queries.push(await runQuery(lib, scenario));
  } finally {
    await api.shutdown();
    fs.rmSync(dataDir, { recursive: true, force: true });
  }
  const head = {
    source: `@actual-app/api ${apiVersion} (npm), headless, local data directory, no server`,
    base_millis: clock.BASE,
    step_millis: clock.STEP_MS,
    today: clock.TODAY,
    seeds: SEEDS,
  };
  const changesNotes =
    'Each scenario starts from the client\'s new budget. Step n runs at base_millis + n * step_millis; ' +
    'rows are every row of the listed tables after the last step, as the client wrote them. Ids are ' +
    'labels substituted for the random ids; the default budget\'s ids (seeds) are left as they are. ' +
    'Names and amounts are invented. Generator: tests/compat/changes.';
  const queriesNotes =
    'A scripted budget, the rows the client left, and what the client itself reads back from them: ' +
    'balances, lists, month figures. Ids are labels, seeds left as they are. Generator: tests/compat/changes.';
  fs.writeFileSync(changesFile, render({ ...head, notes: changesNotes, scenarios: done.changes }));
  fs.writeFileSync(queriesFile, render({ ...head, notes: queriesNotes, scenarios: done.queries }));
}

main().catch(err => {
  console.error(err);
  process.exitCode = 1;
});
