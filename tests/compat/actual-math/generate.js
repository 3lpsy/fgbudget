// Builds each scenario in scenarios.js with upstream's headless client and prints, as one JSON
// document, the rows a server would hold and every month figure the client computed from them.
// Run from a directory whose node_modules holds @actual-app/api (see README.md).
'use strict';

const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { createRequire } = require('node:module');

const requireFromCwd = createRequire(path.join(process.cwd(), 'index.js'));
const api = requireFromCwd('@actual-app/api');
const apiVersion = JSON.parse(
  fs.readFileSync(path.join(process.cwd(), 'node_modules/@actual-app/api/package.json'), 'utf8'),
).version;
const { scenarios, FIRST_MONTH, LAST_MONTH } = require('./scenarios.js');

const UUID = /[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}/gi;
const slug = name => name.toLowerCase().replace(/[^a-z0-9]+/g, '-');

function monthsBetween(first, last) {
  const out = [];
  let [y, m] = first.split('-').map(Number);
  for (;;) {
    const month = `${y}-${String(m).padStart(2, '0')}`;
    out.push(month);
    if (month === last) return out;
    m += 1;
    if (m === 13) [y, m] = [y + 1, 1];
  }
}

// Random ids become stable labels, so a rerun prints the same bytes.
class Labels {
  constructor() {
    this.byId = new Map();
    this.taken = new Set();
  }
  set(id, label) {
    if (this.byId.has(id)) return;
    if (this.taken.has(label)) throw new Error(`duplicate label ${label}`);
    this.taken.add(label);
    this.byId.set(id, label);
  }
  apply(value) {
    const text = JSON.stringify(value).replace(UUID, id => {
      if (!this.byId.has(id)) throw new Error(`unlabelled id ${id}`);
      return this.byId.get(id);
    });
    return JSON.parse(text);
  }
}

async function build(scenario, lib, ids) {
  const key = k => {
    if (!ids.has(k)) throw new Error(`${scenario.name}: unknown key ${k}`);
    return ids.get(k);
  };
  for (const g of await api.getCategoryGroups()) {
    if (!g.is_income) continue;
    ids.set('income-group', g.id);
    for (const c of g.categories) ids.set(slug(c.name), c.id);
  }
  for (const a of scenario.accounts) {
    ids.set(a.key, await api.createAccount({ name: a.name, offbudget: !!a.offbudget }, 0));
  }
  for (const g of scenario.groups) {
    if (g.key !== 'income-group') {
      ids.set(g.key, await api.createCategoryGroup({ name: g.name, hidden: !!g.hidden }));
    }
    for (const c of g.categories) {
      const fields = { name: c.name, group_id: key(g.key), is_income: g.key === 'income-group', hidden: !!c.hidden };
      ids.set(c.key, await api.createCategory(fields));
    }
  }
  const transferPayee = async account =>
    (await api.getPayees()).find(p => p.transfer_acct === key(account)).id;

  for (const step of scenario.steps) {
    const [kind, ...args] = step;
    if (kind === 'txn') {
      const [account, date, amount, category, extra = {}] = args;
      const txn = { date, amount, notes: extra.notes };
      if (category) txn.category = key(category);
      if (extra.transfer) txn.payee = await transferPayee(extra.transfer);
      else txn.payee_name = extra.payee || 'Corner Shop';
      if (extra.split) {
        txn.subtransactions = extra.split.map(([subAmount, subCategory]) => ({
          amount: subAmount,
          ...(subCategory ? { category: key(subCategory) } : {}),
        }));
      }
      await api.addTransactions(key(account), [txn], { runTransfers: true });
    } else if (kind === 'budget') {
      await api.setBudgetAmount(args[0], key(args[1]), args[2]);
    } else if (kind === 'carryover') {
      await api.setBudgetCarryover(args[0], key(args[1]), args[2]);
    } else if (kind === 'auto-hold') {
      // The app's "Enable auto hold" on an income category; the public API refuses income here.
      await lib.send('budget/set-carryover', { startMonth: args[0], category: key(args[1]), flag: args[2] });
    } else if (kind === 'hold') {
      await api.holdBudgetForNextMonth(args[0], args[1]);
    } else if (kind === 'reset-hold') {
      await api.resetBudgetHold(args[0]);
    } else if (kind === 'delete-txn') {
      const rows = lib.db.runQuery('SELECT id FROM transactions WHERE notes = ? AND isChild = 0', [args[0]], true);
      for (const row of rows) await api.deleteTransaction(row.id);
    } else if (kind === 'delete-category') {
      await api.deleteCategory(key(args[0]), args[1] ? key(args[1]) : undefined);
    } else if (kind === 'update-category') {
      await api.updateCategory(key(args[0]), args[1]);
    } else if (kind === 'update-group') {
      await api.updateCategoryGroup(key(args[0]), args[1]);
    } else if (kind === 'update-account') {
      await api.updateAccount(key(args[0]), args[1]);
    } else {
      throw new Error(`${scenario.name}: unknown step ${kind}`);
    }
  }
}

function rawRows(lib, labels, ids) {
  const all = sql => lib.db.runQuery(sql, [], true);
  for (const [k, id] of ids) labels.set(id, k);
  const rows = {
    accounts: all('SELECT id, name, offbudget, closed, tombstone FROM accounts ORDER BY sort_order, name'),
    category_groups: all('SELECT id, name, is_income, sort_order, hidden, tombstone FROM category_groups ORDER BY is_income, sort_order, id'),
    categories: all('SELECT id, name, is_income, cat_group, sort_order, hidden, tombstone FROM categories ORDER BY sort_order, id'),
    // A new file keeps mappings of the default categories the import removed; those are left out.
    category_mapping: all('SELECT id, transferId FROM category_mapping WHERE id IN (SELECT id FROM categories)'),
    // Setting a flag writes a row for every month the client has built, a year past today; rows
    // after the last month printed are left out so the file does not depend on the run date.
    zero_budgets: all(`SELECT id, month, category, amount, carryover FROM zero_budgets WHERE month <= ${LAST_MONTH.replace('-', '')}`),
    zero_budget_months: all(`SELECT id, buffered FROM zero_budget_months WHERE id <= '${LAST_MONTH}' ORDER BY id`),
    payees: all('SELECT id, name, transfer_acct, tombstone FROM payees'),
    transactions: all(
      `SELECT id, isParent, isChild, parent_id, acct, category, amount, description, notes, date,
              transferred_id, starting_balance_flag, tombstone
         FROM transactions`,
    ),
    // Upstream's own grouped query for the sum-amount cells (budget/base.ts), unchanged.
    category_month_sums: all(
      `SELECT t.category AS category, t.date / 100 AS month, SUM(t.amount) AS amount
         FROM v_transactions_internal_alive t
         LEFT JOIN accounts a ON a.id = t.account
        WHERE t.category IS NOT NULL AND a.offbudget = 0
        GROUP BY t.category, t.date / 100`,
    ),
  };
  for (const p of rows.payees) {
    labels.set(p.id, p.transfer_acct ? `payee-transfer-${ids_label(ids, p.transfer_acct)}` : `payee-${slug(p.name)}`);
  }
  const counts = new Map();
  const order = (a, b) =>
    a.isChild - b.isChild || a.date - b.date || a.amount - b.amount ||
    String(a.category).localeCompare(String(b.category));
  for (const t of [...rows.transactions].sort(order)) {
    const base = `txn-${t.notes || 'none'}-${ids_label(ids, t.acct)}${t.isChild ? '-part' : ''}`;
    const n = (counts.get(base) || 0) + 1;
    counts.set(base, n);
    labels.set(t.id, n === 1 ? base : `${base}-${n}`);
  }
  return rows;
}

function ids_label(ids, id) {
  for (const [k, v] of ids) if (v === id) return k;
  throw new Error(`no key for ${id}`);
}

async function monthFigures(lib, month, incomeCategories) {
  const m = await api.getBudgetMonth(month);
  const sheetName = `budget${month.replace('-', '')}`;
  const cell = async name => {
    try {
      return (await lib.send('get-cell', { sheetName, name })).value;
    } catch {
      return null;
    }
  };
  const group = g => ({
    id: g.id,
    ...pick(g, ['budgeted', 'spent', 'balance', 'received']),
    categories: g.categories.map(c => ({ id: c.id, ...pick(c, ['budgeted', 'spent', 'balance', 'carryover', 'received']) })),
  });
  const { categoryGroups, ...summary } = m;
  const autoHold = {};
  for (const id of incomeCategories) autoHold[id] = (await cell(`carryover-${id}`)) === true;
  return {
    ...summary,
    // Cells the app reads that the API's month object leaves out.
    cells: {
      bufferedAuto: await cell('buffered-auto'),
      bufferedSelected: await cell('buffered-selected'),
      incomeCarryover: autoHold,
    },
    categoryGroups: categoryGroups.map(group),
  };
}

function pick(object, names) {
  return Object.fromEntries(names.filter(n => n in object).map(n => [n, object[n]]));
}

async function run(scenario, lib) {
  const ids = new Map();
  const labels = new Labels();
  await api.runImport(scenario.name, async () => {});
  await build(scenario, lib, ids);
  const budgetMonths = await api.getBudgetMonths();
  if (budgetMonths[0] !== FIRST_MONTH) {
    throw new Error(`${scenario.name}: budget starts at ${budgetMonths[0]}, expected ${FIRST_MONTH}`);
  }
  const rows = rawRows(lib, labels, ids);
  const incomeCategories = rows.categories.filter(c => c.is_income && !c.tombstone).map(c => c.id);
  const months = [];
  for (const month of monthsBetween(FIRST_MONTH, LAST_MONTH)) {
    months.push(await monthFigures(lib, month, incomeCategories));
  }
  const out = labels.apply({ name: scenario.name, covers: scenario.covers, first_month: FIRST_MONTH, rows, months });
  // Tables read without an order come out in label order, so the file does not depend on ids.
  const by = (...fields) => (a, b) => {
    for (const f of fields) if (a[f] !== b[f]) return a[f] < b[f] ? -1 : 1;
    return 0;
  };
  // Categories of different groups tie on sort_order; group them as the month figures do.
  const groupIndex = id => out.rows.category_groups.findIndex(g => g.id === id);
  out.rows.categories.sort((a, b) => groupIndex(a.cat_group) - groupIndex(b.cat_group));
  out.rows.category_mapping.sort(by('id'));
  out.rows.zero_budgets.sort(by('month', 'category'));
  out.rows.payees.sort(by('id'));
  out.rows.transactions.sort(by('date', 'id'));
  out.rows.category_month_sums.sort(by('month', 'category'));
  return out;
}

// One row and one month per line: readable diffs without a line per number.
function render(doc) {
  const list = (items, pad) => `[\n${items.map(i => pad + JSON.stringify(i)).join(',\n')}\n${pad.slice(1)}]`;
  const scenario = s =>
    `  {\n   "name": ${JSON.stringify(s.name)},\n   "covers": ${JSON.stringify(s.covers)},\n` +
    `   "first_month": ${JSON.stringify(s.first_month)},\n   "rows": {\n` +
    Object.entries(s.rows).map(([table, rows]) => `    ${JSON.stringify(table)}: ${list(rows, '     ')}`).join(',\n') +
    `\n   },\n   "months": ${list(s.months, '    ')}\n  }`;
  return (
    `{\n "source": ${JSON.stringify(doc.source)},\n "notes": ${JSON.stringify(doc.notes)},\n` +
    ` "scenarios": [\n${doc.scenarios.map(scenario).join(',\n')}\n ]\n}\n`
  );
}

async function main() {
  // The client logs to stdout, so the vectors go to a named file.
  const outFile = process.argv[2];
  if (!outFile) throw new Error('usage: node generate.js <output.json>');
  const dataDir = fs.mkdtempSync(path.join(os.tmpdir(), 'fgbudget-actual-math-'));
  const lib = await api.init({ dataDir });
  const out = [];
  try {
    for (const scenario of scenarios) out.push(await run(scenario, lib));
  } finally {
    await api.shutdown();
    fs.rmSync(dataDir, { recursive: true, force: true });
  }
  const doc = {
    source: `@actual-app/api ${apiVersion} (npm), headless, local data directory, no server`,
    notes:
      'Every figure under months was computed by the upstream client from the rows beside it. ' +
      'Amounts are integers in minor units. Ids are labels substituted for the random ids. ' +
      'Names, payees and amounts are invented. Generator: tests/compat/actual-math.',
    scenarios: out,
  };
  fs.writeFileSync(outFile, render(doc));
}

main().catch(err => {
  console.error(err);
  process.exitCode = 1;
});
