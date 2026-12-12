// What upstream's client reads back from a budget: the lists and figures the read crate must
// reproduce. Every value comes from the client's own API or its own query language.
'use strict';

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

const pick = (object, names) => Object.fromEntries(names.filter(n => n in object).map(n => [n, object[n]]));

// The sidebar's balance bindings: transactions of the account, parents counted and parts not.
async function balances(api, account) {
  const sum = async filter => {
    const query = api.q('transactions').filter({ account, ...filter }).options({ splits: 'none' });
    return (await api.aqlQuery(query.calculate({ $sum: '$amount' }))).data ?? 0;
  };
  return { total: await sum({}), cleared: await sum({ cleared: true }), uncleared: await sum({ cleared: false }) };
}

async function monthFigures(api, lib, month, incomeCategories) {
  const m = await api.getBudgetMonth(month);
  const sheetName = `budget${month.replace('-', '')}`;
  const cell = async name => (await lib.send('get-cell', { sheetName, name })).value;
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

async function readBack(api, lib, scenario) {
  const all = sql => lib.db.runQuery(sql, [], true);
  const accounts = [];
  for (const a of await api.getAccounts()) {
    accounts.push({ ...pick(a, ['id', 'name', 'offbudget', 'closed']), ...(await balances(api, a.id)) });
  }
  const transactions = {};
  for (const a of accounts) {
    transactions[a.id] = (await api.getTransactions(a.id)).map(t => ({
      ...pick(t, ['id', 'is_parent', 'is_child', 'date', 'amount', 'payee', 'category', 'notes', 'cleared', 'reconciled']),
      ...pick(t, ['transfer_id', 'imported_id', 'starting_balance_flag']),
      subtransactions: (t.subtransactions || []).map(s => pick(s, ['id', 'amount', 'category', 'payee', 'transfer_id'])),
    }));
  }
  const groups = await api.getCategoryGroups();
  const incomeCategories = groups.filter(g => g.is_income).flatMap(g => g.categories.map(c => c.id));
  const months = [];
  for (const month of monthsBetween(scenario.first_month, scenario.last_month)) {
    months.push(await monthFigures(api, lib, month, incomeCategories));
  }
  const budgetMonths = await api.getBudgetMonths();
  // The app's "uncategorized" account page (desktop-client/src/queries/index.ts), verbatim.
  const uncategorized = api.q('transactions').filter({
    'account.offbudget': false,
    category: null,
    $or: [{ 'payee.transfer_acct.offbudget': true, 'payee.transfer_acct': null }],
  });
  return {
    budget_months: { first: budgetMonths[0], last: budgetMonths[budgetMonths.length - 1] },
    accounts,
    category_groups: groups.map(g => ({
      ...pick(g, ['id', 'name', 'is_income', 'hidden']),
      categories: g.categories.map(c => pick(c, ['id', 'name', 'hidden'])),
    })),
    payees: (await api.getPayees()).map(p => pick(p, ['id', 'name', 'transfer_acct'])),
    transactions: Object.entries(transactions).map(([account, list]) => ({ account, list })),
    uncategorized: {
      count: (await api.aqlQuery(uncategorized.calculate({ $count: '$id' }))).data,
      ids: (await api.aqlQuery(uncategorized.select('id'))).data.map(row => row.id).sort(),
    },
    // The query behind each sum-amount cell (budget/base.ts), grouped over every category and
    // month at once. The month figures below are the client's own and are the real check.
    category_month_sums: all(
      `SELECT t.category AS category, t.date / 100 AS month, SUM(t.amount) AS amount
         FROM v_transactions_internal_alive t
         LEFT JOIN accounts a ON a.id = t.account
        WHERE t.category IS NOT NULL AND a.offbudget = 0
        GROUP BY t.category, t.date / 100
        ORDER BY 2, 1`,
    ),
    months,
  };
}

module.exports = { readBack };
