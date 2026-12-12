// The comparisons: what /api/v1 reports against what the upstream client reads from the same
// budget. Both sides count money in integer minor units with the same signs, so figures compare as is.
'use strict';

const byId = rows => Object.fromEntries(rows.map(row => [row.id, row]));
const named = row => `${row.id} "${row.name}"`;
// The API's notes are a string, empty for none; the client's are null for none.
const text = value => value || '';

// The API's balance has no cutoff, as the client's sidebar has none; the query's default is today.
const NO_CUTOFF = new Date(9999, 11, 31);

// Everything the comparisons need from the open budget, read once.
async function readClient(api) {
  const accounts = await api.getAccounts();
  for (const account of accounts) account.balance = await api.getAccountBalance(account.id, NO_CUTOFF);
  return {
    accounts: byId(accounts),
    groups: await api.getCategoryGroups(),
    categories: byId(await api.getCategories()),
    payees: byId(await api.getPayees()),
    // No account and no dates: every transaction, a split as one row holding its parts.
    transactions: byId(await api.getTransactions()),
  };
}

function compareAccounts(diff, apiAccounts, client) {
  const fromApi = byId(apiAccounts);
  for (const id of diff.sameIds('account', fromApi, client.accounts, named)) {
    const [a, c] = [fromApi[id], client.accounts[id]];
    diff.same(`account ${named(a)} name`, a.name, c.name);
    diff.same(`account ${named(a)} on_budget`, a.on_budget, !c.offbudget);
    diff.same(`account ${named(a)} closed`, a.closed, c.closed);
    diff.same(`account ${named(a)} balance`, a.balance, c.balance);
  }
}

function compareCategories(diff, apiGroups, client) {
  diff.same('category groups, in display order', apiGroups.map(g => g.id), client.groups.map(g => g.id));
  const [fromApi, fromClient] = [byId(apiGroups), byId(client.groups)];
  for (const id of diff.sameIds('category group', fromApi, fromClient, named)) {
    const [a, c] = [fromApi[id], fromClient[id]];
    const group = `category group ${named(a)}`;
    diff.same(`${group} name`, a.name, c.name);
    diff.same(`${group} is_income`, a.is_income, c.is_income);
    diff.same(`${group} hidden`, a.hidden, c.hidden);
    diff.same(`${group} categories, in display order`, a.categories.map(x => x.id), c.categories.map(x => x.id));
    const theirs = byId(c.categories);
    for (const category of a.categories.filter(x => x.id in theirs)) {
      const label = `category ${named(category)}`;
      diff.same(`${label} name`, category.name, theirs[category.id].name);
      diff.same(`${label} group_id`, category.group_id, theirs[category.id].group_id);
      diff.same(`${label} hidden`, category.hidden, theirs[category.id].hidden);
    }
  }
}

function compareTransactions(diff, apiTransactions, client) {
  const fromApi = byId(apiTransactions);
  const categoryName = id => (id ? (client.categories[id] || {}).name || null : null);
  const accountName = id => (id ? (client.accounts[id] || {}).name || null : null);
  const label = t => `${t.id} (${t.date}, ${t.amount})`;
  for (const id of diff.sameIds('transaction', fromApi, client.transactions, label)) {
    const [a, c] = [fromApi[id], client.transactions[id]];
    const what = `transaction ${label(a)}`;
    diff.same(`${what} date`, a.date, c.date);
    diff.same(`${what} account_id`, a.account_id, c.account);
    diff.same(`${what} account_name`, a.account_name, accountName(c.account));
    diff.same(`${what} amount`, a.amount, c.amount);
    diff.same(`${what} notes`, a.notes, text(c.notes));
    diff.same(`${what} cleared`, a.cleared, !!c.cleared);
    diff.same(`${what} reconciled`, a.reconciled, !!c.reconciled);
    diff.same(`${what} category_id`, a.category_id, c.category || null);
    diff.same(`${what} category_name`, a.category_name, categoryName(c.category));

    const part = p => ({ category_id: p.category_id, category_name: p.category_name, amount: p.amount, notes: p.notes });
    const theirs = (c.subtransactions || []).map(p => ({
      category_id: p.category || null,
      category_name: categoryName(p.category),
      amount: p.amount,
      notes: text(p.notes),
    }));
    diff.same(`${what} splits`, a.splits.map(part), theirs);

    // The client says a transfer through the payee that stands for the other account.
    const payee = c.payee ? client.payees[c.payee] : null;
    const otherAccount = (payee && payee.transfer_acct) || null;
    diff.same(`${what} transfer_account_id`, a.transfer_account_id, otherAccount);
    diff.same(`${what} transfer_account_name`, a.transfer_account_name, accountName(otherAccount));
    if (otherAccount) {
      const direction = c.amount > 0 ? 'from' : 'to';
      diff.same(`${what} payee_name`, a.payee_name, `Transfer ${direction} ${accountName(otherAccount)}`);
      const side = fromApi[c.transfer_id];
      const mirrored = side && { account_id: side.account_id, transfer_account_id: side.transfer_account_id, amount: side.amount, date: side.date };
      diff.same(
        `${what} other side of the transfer (the client links ${c.transfer_id})`,
        mirrored || null,
        { account_id: otherAccount, transfer_account_id: c.account, amount: -c.amount, date: c.date },
      );
    } else {
      diff.same(`${what} payee_id`, a.payee_id, c.payee || null);
      diff.same(`${what} payee_name`, a.payee_name, payee ? payee.name : '');
    }
  }
}

// GET /api/v1/months/{month} against getBudgetMonth: the summary, then every group and category.
function compareMonth(diff, a, c) {
  const month = `month ${a.month}`;
  const summary = {
    total_income: c.totalIncome,
    from_last_month: c.fromLastMonth,
    income_available: c.incomeAvailable,
    last_month_overspent: c.lastMonthOverspent,
    total_budgeted: c.totalBudgeted,
    for_next_month: c.forNextMonth,
    to_budget: c.toBudget,
    total_balance: c.totalBalance,
  };
  for (const [field, theirs] of Object.entries(summary)) diff.same(`${month} ${field}`, a.summary[field], theirs);
  // fgbudget counts spending without a category as spent; the client's total is the rest.
  const categorized = a.summary.total_spent - a.uncategorized.spent;
  diff.same(`${month} total_spent without uncategorized`, categorized, c.totalSpent);

  const fromClient = byId(c.categoryGroups);
  const fromApi = byId([a.income, ...a.groups]);
  for (const id of diff.sameIds(`${month} group`, fromApi, fromClient, named)) {
    const [group, theirGroup] = [fromApi[id], fromClient[id]];
    const expense = id !== a.income.id;
    const figures = expense ? ['budgeted', 'spent', 'balance'] : ['received'];
    for (const field of figures) diff.same(`${month} group ${named(group)} ${field}`, group[field], theirGroup[field]);
    const [mine, theirs] = [byId(group.categories), byId(theirGroup.categories)];
    for (const categoryId of diff.sameIds(`${month} category`, mine, theirs, named)) {
      const what = `${month} category ${named(mine[categoryId])}`;
      for (const field of figures) diff.same(`${what} ${field}`, mine[categoryId][field], theirs[categoryId][field]);
      if (expense) diff.same(`${what} carryover`, mine[categoryId].carryover, !!theirs[categoryId].carryover);
    }
  }
}

module.exports = { readClient, compareAccounts, compareCategories, compareTransactions, compareMonth };
