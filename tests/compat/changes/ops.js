// One scenario step as a call into upstream's client. Every step is the public API's own
// method unless its comment says which internal handler it sends, and why.
'use strict';

// The default budget's categories and groups, under the names scenarios use for them.
const SEEDS = {
  'usual-expenses': 'fc3825fd-b982-4b72-b768-5b30844cf832',
  'income-group': '2E1F5BDB-209B-43F9-AF2C-3CE28E380C00',
  investments: 'a137772f-cf2f-4089-9432-822d2ddc1466',
  food: '541836f1-e756-4473-a5d0-6c1d3f06c7fa',
  general: 'af375fd4-d759-46b3-bffe-74a856151d57',
  bills: 'd4b0f075-3343-4408-91ed-fae94f74e5bf',
  'bills-flexible': '29ec2c58-8cd3-42fe-9187-7b5dfe0f70a6',
  income: '3c1699a5-522a-435e-86dc-93d900a14f0e',
  'starting-balances': '506e8d9d-7ed0-4397-84e4-07a9185dc6b2',
  savings: '6bbd8472-25d4-4cee-8a11-5bd9f7e83d61',
};

// api.updateTransaction and api.deleteTransaction resolve before their work is done: the
// handler returns a property of the promise it should await (server/api.ts). Wait until the
// message log has stopped growing.
async function settled(lib, call) {
  await call;
  const count = () => lib.db.runQuery('SELECT count(*) AS n FROM messages_crdt', [], true)[0].n;
  let last = -1;
  let quiet = 0;
  while (quiet < 3) {
    await new Promise(resolve => setTimeout(resolve, 15));
    const now = count();
    quiet = now === last ? quiet + 1 : 0;
    last = now;
  }
}

function makeOps(api, lib, id) {
  const opt = key => (key == null ? key : id(key));
  const transferPayee = account =>
    lib.db.runQuery('SELECT id FROM payees WHERE transfer_acct = ?', [id(account)], true)[0].id;
  const nameOf = (table, key) => lib.db.runQuery('SELECT name FROM ' + table + ' WHERE id = ?', [id(key)], true)[0].name;
  // A transaction as the API takes it; `transfer_to` names the account whose payee it carries.
  const fields = t => {
    const out = {};
    for (const name of ['date', 'amount', 'notes', 'cleared', 'imported_id', 'imported_payee']) {
      if (name in t) out[name] = t[name];
    }
    if ('category' in t) out.category = opt(t.category);
    if ('payee' in t) out.payee = opt(t.payee);
    if ('account' in t && t.move) out.account = id(t.account);
    if (t.transfer_to) out.payee = transferPayee(t.transfer_to);
    return out;
  };
  const part = p => ({ ...fields(p), ...(p.existing ? { id: id(p.existing) } : {}) });

  return {
    'account-create': s => api.createAccount({ name: s.name, offbudget: !!s.offbudget }, s.balance ?? 0),
    'account-rename': s => api.updateAccount(id(s.account), { name: s.name }),
    'account-close': s => api.closeAccount(id(s.account), opt(s.transfer_account), opt(s.transfer_category)),
    'account-reopen': s => api.reopenAccount(id(s.account)),
    'account-delete': s => api.deleteAccount(id(s.account)),

    'group-create': s => api.createCategoryGroup({ name: s.name, hidden: !!s.hidden }),
    'group-rename': s => api.updateCategoryGroup(id(s.group), { name: s.name }),
    // The client refuses an update without the name, so the app always sends it along.
    'group-hide': s => api.updateCategoryGroup(id(s.group), { name: nameOf('category_groups', s.group), hidden: s.hidden }),
    // The API has no move; this is the handler the app's drag and drop sends.
    'group-move': s => lib.send('category-group-move', { id: id(s.group), targetId: opt(s.before) ?? null }),
    'group-delete': s => api.deleteCategoryGroup(id(s.group), opt(s.transfer)),

    'category-create': s =>
      api.createCategory({ name: s.name, group_id: id(s.group), is_income: !!s.is_income, hidden: !!s.hidden }),
    'category-rename': s => api.updateCategory(id(s.category), { name: s.name }),
    'category-hide': s => api.updateCategory(id(s.category), { name: nameOf('categories', s.category), hidden: s.hidden }),
    // The API has no move; this is the handler the app's drag and drop sends.
    'category-move': s =>
      lib.send('category-move', { id: id(s.category), groupId: id(s.group), targetId: opt(s.before) ?? null }),
    'category-delete': s => api.deleteCategory(id(s.category), opt(s.transfer)),

    'payee-create': s => api.createPayee({ name: s.name }),
    'payee-rename': s => api.updatePayee(id(s.payee), { name: s.name }),
    'payee-merge': s => api.mergePayees(id(s.target), s.sources.map(id)),
    'payee-delete': s => api.deletePayee(id(s.payee)),

    'txn-add': s => {
      const txn = fields(s);
      if (s.parts) txn.subtransactions = s.parts.map(part);
      return api.addTransactions(id(s.account), [txn], { runTransfers: true });
    },
    // For a split part the API takes the fields as the whole part and zeroes what is missing;
    // the app sends the part as it is with the edit applied, and so does this.
    'txn-edit': async s => {
      const set = fields({ ...s.set, move: true });
      const query = api.q('transactions').filter({ id: id(s.txn) }).select('*').options({ splits: 'all' });
      const [row] = (await api.aqlQuery(query)).data;
      const whole = row.is_child ? { ...row, ...set } : set;
      return settled(lib, api.updateTransaction(id(s.txn), whole));
    },
    // The API gives a part without a sort_order its parent's, which loses the parts' order. The
    // app sends each part's own and puts a new one below the last; so does this.
    'txn-split': s => {
      const orders = lib.db
        .runQuery('SELECT id, sort_order FROM transactions WHERE parent_id = ? AND tombstone = 0', [id(s.txn)], true);
      let next = Math.min(0, ...orders.map(row => row.sort_order));
      const ordered = s.parts.map(p => {
        if (orders.length === 0) return part(p);
        const own = p.existing && orders.find(row => row.id === id(p.existing));
        return { ...part(p), sort_order: own ? own.sort_order : (next -= 1) };
      });
      return settled(lib, api.updateTransaction(id(s.txn), { subtransactions: ordered }));
    },
    'txn-delete': s => settled(lib, api.deleteTransaction(id(s.txn))),
    // The app has no single unsplit; deleting every part is how a user gets there.
    'txn-unsplit': async s => {
      const rows = lib.db.runQuery(
        'SELECT id FROM transactions WHERE parent_id = ? AND tombstone = 0 ORDER BY sort_order DESC, id',
        [id(s.txn)],
        true,
      );
      for (const row of rows) await settled(lib, api.deleteTransaction(row.id));
    },

    'budget-set': s => api.setBudgetAmount(s.month, id(s.category), s.amount),
    // The API refuses an income category; the app's "auto hold" sends the same handler for one.
    'budget-carryover': s =>
      lib.send('budget/set-carryover', { startMonth: s.month, category: id(s.category), flag: s.flag }),
    'budget-hold': s => api.holdBudgetForNextMonth(s.month, s.amount),
    'budget-reset-hold': s => api.resetBudgetHold(s.month),
    // Moving money and covering overspending are app actions with no API method.
    'budget-move': s =>
      lib.send('budget/transfer-category', {
        month: s.month,
        amount: s.amount,
        from: s.from === 'to-budget' ? s.from : id(s.from),
        to: s.to === 'to-budget' ? s.to : id(s.to),
        currencyCode: '',
      }),
    'budget-cover': s =>
      lib.send('budget/cover-overspending', {
        month: s.month,
        to: id(s.to),
        from: s.from === 'to-budget' ? s.from : id(s.from),
        ...(s.amount ? { amount: s.amount } : {}),
        currencyCode: '',
      }),

    // Reconciling is client code (desktop-client/src/accounts/reconciliation.ts) that ends in
    // these handlers: lock every cleared row, stamp the account, and, when the statement
    // differs, add the adjustment first. The composition here follows that file by hand.
    reconcile: async s => {
      const account = id(s.account);
      const cleared = () =>
        lib.db.runQuery(
          'SELECT COALESCE(SUM(amount), 0) AS total FROM v_transactions_internal_alive WHERE account = ? AND cleared = 1 AND is_parent = 0',
          [account],
          true,
        )[0].total;
      const difference = s.statement_balance - cleared();
      if (difference !== 0) {
        await lib.send('transactions-batch-update', {
          added: [
            {
              id: require('node:crypto').randomUUID(),
              account,
              cleared: true,
              reconciled: false,
              amount: difference,
              date: s.today,
              notes: 'Reconciliation balance adjustment',
              sort_order: Date.now(),
            },
          ],
          deleted: [],
        });
      }
      const rows = lib.db.runQuery(
        'SELECT id FROM v_transactions_internal_alive WHERE account = ? AND cleared = 1 AND reconciled = 0',
        [account],
        true,
      );
      await lib.send('transactions-batch-update', { updated: rows.map(r => ({ id: r.id, reconciled: true })) });
      await lib.send('account-update', { id: account, last_reconciled: String(Date.now()) });
    },

    'rule-create': s =>
      api.createRule({ stage: s.stage, conditionsOp: s.conditions_op, conditions: s.conditions, actions: s.actions }),
    'rule-update': s =>
      api.updateRule({
        id: id(s.rule),
        stage: s.stage,
        conditionsOp: s.conditions_op,
        conditions: s.conditions,
        actions: s.actions,
      }),
    'rule-delete': s => api.deleteRule(id(s.rule)),

    // The app's rename; it is the one `prefs` message a client sends.
    'budget-name': s => lib.send('save-prefs', { budgetName: s.name }),
  };
}

module.exports = { SEEDS, makeOps };
