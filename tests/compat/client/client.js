// One step of the client check, as one process: upstream's headless client keeps one budget
// open per process, and a fresh process per step is also what two devices are.
// Run through run.sh, from a directory whose node_modules holds @actual-app/api.
'use strict';

const fs = require('node:fs');
const path = require('node:path');
const { createRequire } = require('node:module');

const { Mismatch, check } = require('./check');
const { apiSteps } = require('./api-steps');
const { recurringSteps } = require('./recurring-steps');

const requireFromCwd = createRequire(path.join(process.cwd(), 'index.js'));
const api = requireFromCwd('@actual-app/api');

const [step, dataDir, statePath] = process.argv.slice(2);
const serverURL = (process.env.FGBUDGET_URL || '').replace(/\/+$/, '');
const token = process.env.FGBUDGET_TOKEN || '';
const UPLOAD_WAIT_MS = 60_000;

function readState() {
  return fs.existsSync(statePath) ? JSON.parse(fs.readFileSync(statePath, 'utf8')) : {};
}

function writeState(state) {
  fs.writeFileSync(statePath, JSON.stringify(state, null, 2));
}

async function listFiles() {
  const reply = await fetch(`${serverURL}/sync/list-user-files`, {
    headers: { 'x-actual-token': token },
  });
  check(reply.ok, `list-user-files answered ${reply.status}`);
  return (await reply.json()).data;
}

// runImport starts its upload and does not wait for it, so the server's list is the signal.
async function uploadedFile(name) {
  const deadline = Date.now() + UPLOAD_WAIT_MS;
  for (;;) {
    const found = (await listFiles()).find(file => file.name === name);
    if (found && found.groupId) return found;
    check(Date.now() < deadline, `the server never listed an upload named "${name}"`);
    await new Promise(resolve => setTimeout(resolve, 500));
  }
}

// What a budget holds, keyed by id and reduced to the fields the check compares.
async function snapshot() {
  const accounts = {};
  const transactions = {};
  for (const account of await api.getAccounts()) {
    accounts[account.id] = { name: account.name, offbudget: !!account.offbudget };
    for (const t of await api.getTransactions(account.id, '2024-01-01', '2024-12-31')) {
      transactions[t.id] = {
        account: t.account,
        date: t.date,
        amount: t.amount,
        category: t.category || null,
        notes: t.notes || null,
      };
    }
  }
  const categories = {};
  for (const category of await api.getCategories()) {
    if (!category.is_income) categories[category.id] = { name: category.name };
  }
  return { accounts, categories, transactions };
}

function compare(kind, expected, actual) {
  for (const [id, want] of Object.entries(expected)) {
    const got = actual[id];
    check(got, `${kind} ${id} (${JSON.stringify(want)}) is missing`);
    check(
      JSON.stringify(got) === JSON.stringify(want),
      `${kind} ${id}: expected ${JSON.stringify(want)}, found ${JSON.stringify(got)}`,
    );
  }
}

async function expectSnapshot(expected) {
  const actual = await snapshot();
  for (const kind of ['accounts', 'categories', 'transactions']) {
    compare(kind, expected[kind], actual[kind]);
  }
  const count = kind => Object.keys(actual[kind]).length;
  check(
    count('transactions') === Object.keys(expected.transactions).length,
    `expected ${Object.keys(expected.transactions).length} transactions, found ${count('transactions')}`,
  );
}

async function openLocal(state) {
  const local = (await api.getBudgets()).find(b => b.id && b.cloudFileId === state.fileId);
  check(local, `no local budget for file ${state.fileId} in ${dataDir}`);
  await api.loadBudget(local.id);
}

const steps = {
  // Device A makes a budget and uploads it.
  async create() {
    const name = `Compat ${Date.now()}`;
    await api.runImport(name, async () => {
      await api.createAccount({ name: 'Opening Checking', offbudget: false }, 0);
    });
    const file = await uploadedFile(name);
    writeState({ name, fileId: file.fileId, groupId: file.groupId });
    console.error(`uploaded "${name}" as file ${file.fileId}, group ${file.groupId}`);
  },

  // Device A adds accounts, categories and transactions, and syncs them as messages.
  async populate() {
    const state = readState();
    await openLocal(state);
    const savings = await api.createAccount({ name: 'Rainy Day', offbudget: false }, 0);
    const brokerage = await api.createAccount({ name: 'Index Fund', offbudget: true }, 0);
    const group = await api.createCategoryGroup({ name: 'Household' });
    const food = await api.createCategory({ name: 'Groceries', group_id: group });
    const power = await api.createCategory({ name: 'Electricity', group_id: group });
    await api.addTransactions(savings, [
      { date: '2024-03-04', amount: -4250, category: food, notes: 'invented one' },
      { date: '2024-03-09', amount: -8100, category: power, notes: 'invented two' },
      { date: '2024-03-15', amount: 250000, notes: 'invented three' },
    ]);
    await api.addTransactions(brokerage, [{ date: '2024-03-20', amount: 50000 }]);
    await api.sync();
    const expected = await snapshot();
    check(Object.keys(expected.transactions).length === 4, 'device A lost its own transactions');
    writeState({ ...state, expected });
  },

  // Device B, with nothing on disk, downloads the file, checks it, changes it and syncs.
  async 'download-and-change'() {
    const state = readState();
    await api.downloadBudget(state.groupId);
    await expectSnapshot(state.expected);
    const expected = state.expected;
    const [account] = Object.entries(expected.accounts).find(([, a]) => a.name === 'Rainy Day');
    await api.updateAccount(account, { name: 'Rainy Day Renamed' });
    await api.addTransactions(account, [{ date: '2024-04-02', amount: -1999, notes: 'from device B' }]);
    await api.sync();
    writeState({ ...state, expected: await snapshot() });
  },

  // Device A syncs and must now hold what device B changed.
  async receive() {
    const state = readState();
    await openLocal(state);
    await api.sync();
    await expectSnapshot(state.expected);
  },

  // A third device downloads: the file the server packs holds both devices' changes.
  async 'download-again'() {
    const state = readState();
    await api.downloadBudget(state.groupId);
    await expectSnapshot(state.expected);
    await api.sync();
    await expectSnapshot(state.expected);
  },

  // fgbudget's own API beside the client, on a budget made through /api/v1.
  ...apiSteps({ api, serverURL, token, readState, writeState }),
  // Recurring items, on the same budget, when the server has them on.
  ...recurringSteps({ api, serverURL, token, budgetId: () => process.env.FGBUDGET_BUDGET_ID || (readState().apiBudget || {}).id }),
};
// Steps that never open a budget with the client.
const WITHOUT_CLIENT = new Set(['make-api-budget']);

async function main() {
  if (!steps[step] || !dataDir || !statePath || !serverURL || !token) {
    console.error('usage: FGBUDGET_URL=<url> FGBUDGET_TOKEN=<key> node client.js <step> <data dir> <state file>');
    console.error(`steps: ${Object.keys(steps).join(', ')}`);
    process.exit(2);
  }
  if (WITHOUT_CLIENT.has(step)) return steps[step]();
  fs.mkdirSync(dataDir, { recursive: true });
  // The key travels where a session token does: the x-actual-token header.
  await api.init({ dataDir, serverURL, sessionToken: token });
  try {
    await steps[step]();
  } finally {
    await api.shutdown();
  }
}

main().then(
  () => console.error(`ok: ${step}`),
  error => {
    const kind = error instanceof Mismatch ? 'MISMATCH' : 'ERROR';
    console.error(`${kind} in ${step}: ${error.stack || error.message || error}`);
    process.exit(1);
  },
);
