// Makes a budget the way the web UI does, through /api/v1 alone: accounts, categories, budgeted
// amounts and transactions of every shape the comparison reads. Every name and amount is invented.
'use strict';

const { check } = require('./check');
const { fgApi } = require('./fgapi');

function monthBefore(month) {
  const [year, number] = month.split('-').map(Number);
  return number === 1 ? `${year - 1}-12` : `${year}-${String(number - 1).padStart(2, '0')}`;
}

async function seedBudget(serverURL, token) {
  const name = `Api Compat ${Date.now()}`;
  const budget = await fgApi(serverURL, token).create('/budgets', { name });
  const api = fgApi(serverURL, token, budget.id);

  const account = (accountName, kind, on_budget, starting_balance) =>
    api.create('/accounts', { name: accountName, kind, on_budget, starting_balance });
  const checking = await account('Harbor Checking', 'checking', true, 250000);
  const savings = await account('Lantern Savings', 'savings', true, 80000);
  await account('Moss Brokerage', 'investment', false, 500000);
  const wallet = await account('Old Wallet', 'cash', true, 1500);
  // Closing moves the balance to checking as a transfer the server writes itself.
  await api.post(`/accounts/${wallet.id}/close`, { transfer_account_id: checking.id });

  // The server dates a starting balance by its own clock, so that date is its today.
  const today = checking.updated;
  check(/^\d{4}-\d{2}-\d{2}$/.test(today || ''), `the new account has no dated starting balance: ${JSON.stringify(checking)}`);
  const month = today.slice(0, 7);
  const lastMonth = monthBefore(month);

  const group = await api.create('/category-groups', { name: 'Compat Home' });
  const category = categoryName => api.create('/categories', { group_id: group.id, name: categoryName });
  const food = await category('Compat Groceries');
  const power = await category('Compat Power');
  const unused = await category('Compat Put Away');
  await api.patch(`/categories/${unused.id}`, { hidden: true });
  const income = (await api.get('/category-groups')).find(g => g.is_income).categories[0];

  // Last month is budgeted and spent in too, so this month's figures carry something over.
  await api.patch(`/months/${lastMonth}/categories/${food.id}`, { budgeted: 10000 });
  await api.patch(`/months/${month}/categories/${food.id}`, { budgeted: 40000 });
  await api.patch(`/months/${month}/categories/${power.id}`, { budgeted: 12000, carryover: true });

  const transaction = fields => ({
    date: today,
    account_id: checking.id,
    payee_name: '',
    category_id: null,
    notes: '',
    cleared: false,
    transfer_account_id: null,
    splits: [],
    ...fields,
  });
  const add = fields => api.create('/transactions', transaction(fields));

  await add({ date: `${lastMonth}-15`, payee_name: 'Fernhill Market', category_id: food.id, amount: -3210 });
  await add({ payee_name: 'Fernhill Market', category_id: food.id, amount: -5425, notes: 'weekly shop', cleared: true });
  await add({ payee_name: 'Brightline Energy', category_id: power.id, amount: -14100 });
  await add({ payee_name: 'Invented Employer', category_id: income.id, amount: 150000, cleared: true });
  await add({
    payee_name: 'Corner Depot',
    amount: -9000,
    notes: 'one receipt',
    splits: [
      { category_id: food.id, amount: -6000, notes: 'food part' },
      { category_id: power.id, amount: -3000, notes: 'bulbs' },
    ],
  });
  await add({ amount: -20000, notes: 'monthly saving', transfer_account_id: savings.id });

  const edited = await add({ payee_name: 'Typo Shop', category_id: food.id, amount: -1111 });
  await api.put(
    `/transactions/${edited.id}`,
    transaction({ payee_name: 'Fixed Shop', category_id: power.id, amount: -1234, notes: 'edited' }),
  );
  const deleted = await add({ payee_name: 'Mistake Stall', category_id: food.id, amount: -777 });
  await api.remove(`/transactions/${deleted.id}`);

  return { id: budget.id, name, deletedTransaction: deleted.id };
}

module.exports = { seedBudget };
