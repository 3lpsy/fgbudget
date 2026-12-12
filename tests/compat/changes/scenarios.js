// Invented budgets. A scenario is a list of steps run in order on the client's new budget; a
// step names what it creates (`key`) and refers to earlier rows by those names. The default
// budget's groups and categories go by the names in ops.js `SEEDS`.
'use strict';

const checking = { op: 'account-create', key: 'checking', name: 'Checking' };
const reserve = { op: 'account-create', key: 'reserve', name: 'Reserve' };
const brokerage = { op: 'account-create', key: 'brokerage', name: 'Brokerage', offbudget: true };
const shop = { op: 'payee-create', key: 'shop', name: 'Corner Shop' };
const employer = { op: 'payee-create', key: 'employer', name: 'Acme Payroll' };

const txn = (key, account, date, amount, rest = {}) => ({ op: 'txn-add', key, account, date, amount, ...rest });
const spend = (key, date, amount, category, notes) =>
  txn(key, 'checking', date, amount, { payee: 'shop', category, notes });
const pay = (key, date, amount) => txn(key, 'checking', date, amount, { payee: 'employer', category: 'income' });
const budget = (month, category, amount) => ({ op: 'budget-set', month, category, amount });

const changes = [
  {
    name: 'account-create',
    covers: 'accounts on and off budget, sort order per kind, the transfer payee, starting balances and their payee and category',
    steps: [
      checking,
      { ...reserve, balance: 125000 },
      { ...brokerage, balance: 990000 },
      { op: 'account-create', key: 'card', name: 'Card', balance: -4200 },
      { op: 'account-create', key: 'pension', name: 'Pension', offbudget: true },
    ],
  },
  {
    name: 'account-rename-reopen',
    covers: 'renaming an account, closing one whose balance is zero, reopening it',
    steps: [
      checking,
      shop,
      spend('out', '2026-03-02', -1500, 'food'),
      spend('back', '2026-03-03', 1500, 'food'),
      { op: 'account-rename', account: 'checking', name: 'Everyday' },
      { op: 'account-close', account: 'checking' },
      { op: 'account-reopen', account: 'checking' },
      { op: 'account-close', account: 'checking' },
    ],
  },
  {
    name: 'account-close-empty',
    covers: 'closing an account with no transactions deletes it and leaves its payee',
    steps: [checking, reserve, { op: 'account-close', account: 'reserve' }],
  },
  {
    name: 'account-close-transfer',
    covers: 'closing with a balance: the closing transfer to an on-budget account, and to an off-budget one with a category',
    steps: [
      { ...checking, balance: 80000 },
      { ...reserve, balance: 30000 },
      brokerage,
      { op: 'account-close', key: 'closing', account: 'checking', transfer_account: 'reserve' },
      { op: 'account-close', key: 'closing2', account: 'reserve', transfer_account: 'brokerage', transfer_category: 'savings' },
    ],
  },
  {
    name: 'account-delete',
    covers: 'deleting an account with transactions: every row tombstoned, transfers elsewhere unlinked, the payee deleted',
    steps: [
      { ...checking, balance: 50000 },
      reserve,
      shop,
      spend('bread', '2026-03-02', -1250, 'food'),
      txn('move', 'checking', '2026-03-03', -5000, { transfer_to: 'reserve' }),
      txn('in', 'reserve', '2026-03-04', -700, { transfer_to: 'checking' }),
      txn('mixed', 'checking', '2026-03-05', -3000, {
        payee: 'shop',
        parts: [
          { key: 'mixed-a', amount: -1000, category: 'food' },
          { key: 'mixed-b', amount: -2000, category: 'general' },
        ],
      }),
      { op: 'account-delete', account: 'checking' },
    ],
  },
  {
    name: 'group-create-edit',
    covers: 'new groups at the end, hidden, renamed, hidden later and shown again',
    steps: [
      { op: 'group-create', key: 'home', name: 'Home' },
      { op: 'group-create', key: 'travel', name: 'Travel', hidden: true },
      { op: 'group-rename', group: 'home', name: 'House' },
      { op: 'group-hide', group: 'home', hidden: true },
      { op: 'group-hide', group: 'travel', hidden: false },
    ],
  },
  {
    name: 'group-move',
    covers: 'moving a group before another and to the end',
    steps: [
      { op: 'group-create', key: 'home', name: 'Home' },
      { op: 'group-create', key: 'travel', name: 'Travel' },
      { op: 'group-move', group: 'travel', before: 'usual-expenses' },
      { op: 'group-move', group: 'usual-expenses', before: null },
      { op: 'group-move', group: 'home', before: 'investments' },
    ],
  },
  {
    name: 'group-delete',
    covers: 'deleting a group deletes its categories and leaves their mappings and budgets',
    steps: [
      checking,
      shop,
      spend('bread', '2026-03-02', -1250, 'food'),
      budget('2026-03', 'food', 40000),
      { op: 'group-delete', group: 'usual-expenses' },
    ],
  },
  {
    name: 'group-delete-transfer',
    covers: 'deleting a group into a category: budgets added to the target in every month, mappings repointed',
    steps: [
      checking,
      shop,
      spend('bread', '2026-03-02', -1250, 'food'),
      budget('2026-03', 'food', 40000),
      budget('2026-03', 'bills', 15000),
      budget('2026-04', 'general', 2500),
      budget('2026-03', 'savings', 10000),
      { op: 'group-delete', group: 'usual-expenses', transfer: 'savings' },
    ],
  },
  {
    name: 'category-create',
    covers: 'a new category goes first in its group, alone in a new group, into the income group, hidden',
    steps: [
      { op: 'category-create', key: 'pets', name: 'Pets', group: 'usual-expenses' },
      { op: 'category-create', key: 'gifts', name: '  Gifts ', group: 'usual-expenses', hidden: true },
      { op: 'group-create', key: 'home', name: 'Home' },
      { op: 'category-create', key: 'repairs', name: 'Repairs', group: 'home' },
      { op: 'category-create', key: 'garden', name: 'Garden', group: 'home' },
      { op: 'category-create', key: 'interest', name: 'Interest', group: 'income-group', is_income: true },
    ],
  },
  {
    name: 'category-create-shove',
    covers: 'sixteen categories created in one group: the gap at the front closes and the rest are shoved along',
    steps: [
      { op: 'group-create', key: 'home', name: 'Home' },
      ...Array.from({ length: 17 }, (_, n) => ({
        op: 'category-create',
        key: `c${n + 1}`,
        name: `Item ${n + 1}`,
        group: 'home',
      })),
    ],
  },
  {
    name: 'category-edit-move',
    covers: 'renaming and hiding a category, moving it within its group, to another group and to the end',
    steps: [
      { op: 'category-rename', category: 'food', name: 'Groceries' },
      { op: 'category-hide', category: 'general', hidden: true },
      { op: 'category-hide', category: 'general', hidden: false },
      { op: 'category-move', category: 'bills', group: 'usual-expenses', before: 'food' },
      { op: 'category-move', category: 'general', group: 'investments', before: 'savings' },
      { op: 'category-move', category: 'food', group: 'usual-expenses', before: null },
      { op: 'category-move', category: 'bills-flexible', group: 'investments', before: null },
    ],
  },
  {
    name: 'category-delete',
    covers: 'deleting a category without a target: tombstoned, its transactions, mapping and budgets untouched',
    steps: [
      checking,
      shop,
      spend('bread', '2026-03-02', -1250, 'food'),
      budget('2026-03', 'food', 40000),
      { op: 'category-delete', category: 'food' },
    ],
  },
  {
    name: 'category-delete-transfer',
    covers: 'deleting into another category: its budget added to the target in every month the client has built, the mapping repointed',
    steps: [
      checking,
      shop,
      spend('bread', '2026-01-10', -1250, 'food'),
      budget('2026-01', 'food', 40000),
      budget('2026-03', 'food', 30000),
      budget('2026-03', 'general', 5000),
      budget('2026-05', 'general', 700),
      { op: 'category-delete', category: 'food', transfer: 'general' },
    ],
  },
  {
    name: 'category-delete-chain',
    covers: 'deleting a category that was itself a target forwards the earlier mappings; income into income moves no budget',
    steps: [
      budget('2026-03', 'food', 40000),
      budget('2026-03', 'bills', 100),
      { op: 'category-delete', category: 'food', transfer: 'general' },
      { op: 'category-delete', category: 'general', transfer: 'bills' },
      { op: 'category-create', key: 'interest', name: 'Interest', group: 'income-group', is_income: true },
      { op: 'category-delete', category: 'interest', transfer: 'income' },
    ],
  },
  {
    name: 'payee-create-edit',
    covers: 'a payee and its mapping, renamed, deleted',
    steps: [
      shop,
      employer,
      { op: 'payee-rename', payee: 'shop', name: 'Corner Store' },
      { op: 'payee-delete', payee: 'employer' },
    ],
  },
  {
    name: 'payee-merge',
    covers: 'merging payees repoints their mappings, and a second merge forwards the first',
    steps: [
      checking,
      shop,
      { op: 'payee-create', key: 'shop2', name: 'Corner Shop Ltd' },
      { op: 'payee-create', key: 'shop3', name: 'CORNER SHOP 0042' },
      { op: 'payee-create', key: 'market', name: 'Market' },
      spend('bread', '2026-03-02', -1250, 'food'),
      txn('milk', 'checking', '2026-03-03', -300, { payee: 'shop2', category: 'food' }),
      { op: 'payee-merge', target: 'shop', sources: ['shop2', 'shop3'] },
      { op: 'payee-merge', target: 'market', sources: ['shop'] },
    ],
  },
  {
    name: 'txn-add',
    covers: 'plain transactions: every field, uncleared, no payee or category, a category refused by an off-budget account',
    steps: [
      checking,
      brokerage,
      shop,
      spend('bread', '2026-03-02', -1250, 'food', 'bread'),
      txn('full', 'checking', '2026-03-03', -9900, {
        payee: 'shop',
        category: 'general',
        notes: 'soap #home',
        cleared: false,
        imported_id: 'bank-0001',
        imported_payee: 'CORNER SHOP 0042',
      }),
      txn('bare', 'checking', '2026-03-04', 0),
      txn('fund', 'brokerage', '2026-03-05', 20000, { payee: 'shop', category: 'savings' }),
    ],
  },
  {
    name: 'txn-edit-delete',
    covers: 'editing amount, date, notes, category, payee and cleared; clearing fields; moving to an off-budget account; deleting',
    steps: [
      checking,
      brokerage,
      shop,
      employer,
      spend('bread', '2026-03-02', -1250, 'food', 'bread'),
      spend('soap', '2026-03-03', -400, 'general', 'soap'),
      spend('gone', '2026-03-04', -100, 'food', 'gone'),
      { op: 'txn-edit', txn: 'bread', set: { amount: -1300, date: '2026-03-05', notes: 'rye', cleared: false } },
      { op: 'txn-edit', txn: 'bread', set: { category: 'general', payee: 'employer' } },
      { op: 'txn-edit', txn: 'bread', set: { notes: null, category: null, payee: null } },
      { op: 'txn-edit', txn: 'soap', set: { account: 'brokerage' } },
      { op: 'txn-delete', txn: 'gone' },
    ],
  },
  {
    name: 'transfer-add',
    covers: 'transfers between on-budget accounts, to and from an off-budget one, between two off-budget ones',
    steps: [
      checking,
      reserve,
      brokerage,
      { op: 'account-create', key: 'pension', name: 'Pension', offbudget: true },
      txn('on-on', 'checking', '2026-03-02', -5000, { transfer_to: 'reserve', category: 'food', notes: 'buffer' }),
      txn('on-off', 'checking', '2026-03-03', -7000, { transfer_to: 'brokerage', category: 'savings' }),
      txn('off-on', 'brokerage', '2026-03-04', -900, { transfer_to: 'checking', cleared: false }),
      txn('off-off', 'brokerage', '2026-03-05', -100, { transfer_to: 'pension' }),
    ],
  },
  {
    name: 'transfer-edit',
    covers: 'a transfer edited: amount and notes follow, the other account changes, a payee turns it into a plain transaction and back',
    steps: [
      checking,
      reserve,
      brokerage,
      shop,
      txn('move', 'checking', '2026-03-02', -5000, { transfer_to: 'reserve', notes: 'buffer' }),
      spend('bread', '2026-03-03', -1250, 'food', 'bread'),
      txn('keep', 'checking', '2026-03-04', -800, { transfer_to: 'reserve' }),
      { op: 'txn-edit', txn: 'move', set: { amount: -6000, notes: 'bigger buffer' } },
      { op: 'txn-edit', txn: 'move', set: { transfer_to: 'brokerage', category: 'savings' } },
      { op: 'txn-edit', txn: 'bread', set: { transfer_to: 'reserve' } },
      { op: 'txn-edit', txn: 'keep', set: { payee: 'shop', category: 'food' } },
    ],
  },
  {
    name: 'transfer-delete',
    covers: 'deleting either side of a transfer deletes the other',
    steps: [
      checking,
      reserve,
      txn('a', 'checking', '2026-03-02', -5000, { transfer_to: 'reserve' }),
      txn('b', 'checking', '2026-03-03', -700, { transfer_to: 'reserve' }),
      { op: 'txn-delete', txn: 'a' },
      { op: 'txn-delete', txn: 'b~' },
    ],
  },
  {
    name: 'split-add',
    covers: 'a split added whole: parent and parts, a part with no category, a part that is a transfer',
    steps: [
      checking,
      reserve,
      shop,
      txn('mixed', 'checking', '2026-03-04', -6000, {
        payee: 'shop',
        notes: 'mixed',
        cleared: false,
        parts: [
          { key: 'mixed-a', amount: -1000, category: 'food' },
          { key: 'mixed-b', amount: -2000, notes: 'no category' },
          { key: 'mixed-c', amount: -3000, transfer_to: 'reserve', notes: 'aside' },
        ],
      }),
    ],
  },
  {
    name: 'split-existing',
    covers: 'splitting a plain transaction, then replacing its parts: one kept and changed, one dropped, one added',
    steps: [
      checking,
      shop,
      spend('shopping', '2026-03-04', -3000, 'food', 'shopping'),
      {
        op: 'txn-split',
        txn: 'shopping',
        parts: [
          { key: 'p1', amount: -1000, category: 'food' },
          { key: 'p2', amount: -2000, category: 'general' },
        ],
      },
      {
        op: 'txn-split',
        txn: 'shopping',
        parts: [
          { existing: 'p1', amount: -500, category: 'bills' },
          { key: 'p3', amount: -2500, category: 'savings', notes: 'new part' },
        ],
      },
    ],
  },
  {
    name: 'split-parent-edit',
    covers: 'editing a split parent: date, cleared and payee reach its parts',
    steps: [
      checking,
      shop,
      employer,
      txn('mixed', 'checking', '2026-03-04', -3000, {
        payee: 'shop',
        parts: [
          { key: 'mixed-a', amount: -1000, category: 'food' },
          { key: 'mixed-b', amount: -2000, category: 'general' },
        ],
      }),
      { op: 'txn-edit', txn: 'mixed', set: { date: '2026-03-06', cleared: false, payee: 'employer', notes: 'moved' } },
    ],
  },
  {
    name: 'split-part-edit',
    covers: 'editing one part: category and notes, a part turned into a transfer, a zero part deleted',
    steps: [
      checking,
      reserve,
      shop,
      txn('mixed', 'checking', '2026-03-04', -3000, {
        payee: 'shop',
        parts: [
          { key: 'mixed-a', amount: -1000, category: 'food' },
          { key: 'mixed-b', amount: -2000, category: 'general' },
          { key: 'mixed-c', amount: 0, category: 'food' },
        ],
      }),
      { op: 'txn-edit', txn: 'mixed-a', set: { category: 'bills', notes: 'utilities' } },
      { op: 'txn-edit', txn: 'mixed-b', set: { transfer_to: 'reserve' } },
      { op: 'txn-delete', txn: 'mixed-c' },
    ],
  },
  {
    name: 'split-delete',
    covers: 'deleting a split parent deletes its parts and the transfer a part made',
    steps: [
      checking,
      reserve,
      shop,
      txn('mixed', 'checking', '2026-03-04', -3000, {
        payee: 'shop',
        parts: [
          { key: 'mixed-a', amount: -1000, category: 'food' },
          { key: 'mixed-b', amount: -2000, transfer_to: 'reserve' },
        ],
      }),
      { op: 'txn-delete', txn: 'mixed' },
    ],
  },
  {
    name: 'split-unsplit',
    covers: 'removing every part turns the parent back into a plain transaction',
    steps: [
      checking,
      shop,
      txn('mixed', 'checking', '2026-03-04', -3000, {
        payee: 'shop',
        parts: [
          { key: 'mixed-a', amount: -1000, category: 'food' },
          { key: 'mixed-b', amount: -2000, category: 'general' },
        ],
      }),
      { op: 'txn-unsplit', txn: 'mixed' },
    ],
  },
  {
    name: 'budget-set',
    covers: 'a budgeted amount inserted, changed, zeroed, negative, in other months',
    steps: [
      budget('2026-03', 'food', 40000),
      budget('2026-03', 'food', 42500),
      budget('2026-03', 'bills', 0),
      budget('2026-04', 'general', -1500),
      budget('2025-11', 'food', 100),
    ],
  },
  {
    name: 'budget-carryover',
    covers: 'rollover set from a month on, cleared from a later month, and auto hold on an income category',
    steps: [
      budget('2026-03', 'food', 40000),
      { op: 'budget-carryover', month: '2026-03', category: 'food', flag: true },
      { op: 'budget-carryover', month: '2026-06', category: 'food', flag: false },
      { op: 'budget-carryover', month: '2026-12', category: 'income', flag: true },
    ],
  },
  {
    name: 'budget-hold',
    covers: 'holding for next month: within what is available, capped at it, added to an earlier hold, reset',
    steps: [
      checking,
      employer,
      pay('pay', '2026-03-05', 300000),
      budget('2026-03', 'food', 40000),
      { op: 'budget-hold', month: '2026-03', amount: 50000 },
      { op: 'budget-hold', month: '2026-03', amount: 10000 },
      { op: 'budget-hold', month: '2026-03', amount: 900000 },
      { op: 'budget-hold', month: '2026-04', amount: 100 },
      { op: 'budget-reset-hold', month: '2026-04' },
    ],
  },
  {
    name: 'budget-hold-refused',
    covers: 'a hold with nothing to budget writes nothing',
    steps: [budget('2026-03', 'food', 40000), { op: 'budget-hold', month: '2026-03', amount: 5000 }],
  },
  {
    name: 'budget-move',
    covers: 'moving money between categories and back to the budget, with the note each move appends',
    steps: [
      budget('2026-03', 'food', 40000),
      { op: 'budget-move', month: '2026-03', from: 'food', to: 'bills', amount: 1500 },
      { op: 'budget-move', month: '2026-03', from: 'food', to: 'to-budget', amount: 123456 },
      { op: 'budget-move', month: '2026-04', from: 'general', to: 'food', amount: 5 },
    ],
  },
  {
    name: 'budget-cover',
    covers: 'covering overspending from a category, in part, and from the money to budget',
    steps: [
      checking,
      shop,
      employer,
      pay('pay', '2026-03-05', 300000),
      budget('2026-03', 'food', 10000),
      budget('2026-03', 'bills', 20000),
      budget('2026-03', 'general', 500),
      spend('feast', '2026-03-10', -25000, 'food'),
      spend('soap', '2026-03-11', -4500, 'general'),
      spend('fees', '2026-03-12', -900, 'bills-flexible'),
      { op: 'budget-cover', month: '2026-03', to: 'food', from: 'bills' },
      { op: 'budget-cover', month: '2026-03', to: 'general', from: 'bills', amount: 1000 },
      { op: 'budget-cover', month: '2026-03', to: 'bills-flexible', from: 'to-budget' },
      { op: 'budget-cover', month: '2026-03', to: 'general', from: 'bills' },
    ],
  },
  {
    name: 'reconcile-exact',
    covers: 'a statement that matches: every cleared row locked, split parts included, the account stamped',
    steps: [
      { ...checking, balance: 50000 },
      shop,
      spend('bread', '2026-03-02', -1250, 'food'),
      txn('pending', 'checking', '2026-03-03', -700, { payee: 'shop', category: 'food', cleared: false }),
      txn('mixed', 'checking', '2026-03-04', -3000, {
        payee: 'shop',
        parts: [
          { key: 'mixed-a', amount: -1000, category: 'food' },
          { key: 'mixed-b', amount: -2000, category: 'general' },
        ],
      }),
      { op: 'reconcile', account: 'checking', statement_balance: 45750 },
    ],
  },
  {
    name: 'reconcile-adjust',
    covers: 'a statement that differs: the adjustment transaction, then the lock',
    steps: [
      { ...checking, balance: 50000 },
      shop,
      spend('bread', '2026-03-02', -1250, 'food'),
      { op: 'reconcile', key: 'adjustment', account: 'checking', statement_balance: 48000 },
    ],
  },
  {
    name: 'rule-create-edit',
    covers: 'a rule row from serialized conditions and actions, changed, deleted',
    steps: [
      {
        op: 'rule-create',
        key: 'coffee',
        stage: null,
        conditions_op: 'and',
        conditions: [{ field: 'imported_payee', op: 'contains', value: 'coffee' }],
        actions: [{ op: 'set', field: 'category', value: '541836f1-e756-4473-a5d0-6c1d3f06c7fa' }],
      },
      {
        op: 'rule-create',
        key: 'fees',
        stage: 'post',
        conditions_op: 'or',
        conditions: [
          { field: 'notes', op: 'is', value: 'fee' },
          { field: 'amount', op: 'is', value: -250 },
        ],
        actions: [{ op: 'set', field: 'notes', value: 'bank fee' }],
      },
      {
        op: 'rule-update',
        rule: 'coffee',
        stage: 'pre',
        conditions_op: 'or',
        conditions: [{ field: 'imported_payee', op: 'contains', value: 'espresso' }],
        actions: [{ op: 'set', field: 'category', value: 'af375fd4-d759-46b3-bffe-74a856151d57' }],
      },
      { op: 'rule-delete', rule: 'fees' },
    ],
  },
  {
    name: 'budget-name',
    covers: 'renaming the budget: the one prefs message',
    steps: [{ op: 'budget-name', name: 'Household 2026' }],
  },
];

// What the client reads back. One budget with every case the read crate must agree on.
const queries = [
  {
    name: 'household',
    covers:
      'balances by cleared state, on and off budget, a closed account; payee and category order; splits and transfers ' +
      'as the client lists them; month figures with a deleted category, a merged payee, rollover and a hold',
    first_month: '2025-10',
    last_month: '2026-06',
    steps: [
      { ...checking, balance: 120000 },
      { ...reserve, balance: 500000 },
      { ...brokerage, balance: 2500000 },
      { op: 'account-create', key: 'old', name: 'Old Account' },
      shop,
      employer,
      { op: 'payee-create', key: 'landlord', name: 'landlord' },
      { op: 'payee-create', key: 'shop2', name: 'Corner Shop Ltd' },
      { op: 'category-create', key: 'pets', name: 'Pets', group: 'usual-expenses' },
      { op: 'category-create', key: 'secret', name: 'Secret', group: 'usual-expenses', hidden: true },
      { op: 'group-create', key: 'travel', name: 'Travel' },
      { op: 'category-create', key: 'trips', name: 'Trips', group: 'travel' },
      pay('pay1', '2026-01-05', 300000),
      pay('pay2', '2026-02-05', 310000),
      pay('pay3', '2026-03-05', 320000),
      spend('f1', '2026-01-10', -45000, 'food', 'groceries'),
      spend('f2', '2026-02-10', -30000, 'food', 'groceries again'),
      txn('rent1', 'checking', '2026-01-02', -120000, { payee: 'landlord', category: 'bills', imported_id: 'bank-0101' }),
      txn('rent2', 'checking', '2026-02-02', -120000, { payee: 'landlord', category: 'bills', imported_id: 'bank-0201' }),
      txn('rent3', 'checking', '2026-03-02', -120000, { payee: 'landlord', category: 'bills', cleared: false }),
      txn('vet', 'checking', '2026-02-14', -8000, { payee: 'shop2', category: 'pets', notes: 'vet visit' }),
      txn('hidden', 'checking', '2026-02-15', -1500, { payee: 'shop', category: 'secret' }),
      txn('trip', 'checking', '2026-03-08', -20000, { payee: 'shop', category: 'trips', cleared: false }),
      txn('nocat', 'checking', '2026-03-09', -333, { payee: 'shop', notes: 'what was this' }),
      txn('save', 'checking', '2026-01-20', -25000, { transfer_to: 'reserve', notes: 'to reserve' }),
      txn('invest', 'checking', '2026-02-20', -40000, { transfer_to: 'brokerage', category: 'savings' }),
      txn('invest-nocat', 'checking', '2026-03-10', -1000, { transfer_to: 'brokerage' }),
      txn('gain', 'brokerage', '2026-03-01', 12345, { payee: 'employer', notes: 'off budget' }),
      txn('mixed', 'checking', '2026-03-04', -6000, {
        payee: 'shop',
        notes: 'mixed',
        parts: [
          { key: 'mixed-a', amount: -1000, category: 'food' },
          { key: 'mixed-b', amount: -2000, notes: 'no category' },
          { key: 'mixed-c', amount: -3000, transfer_to: 'reserve' },
        ],
      }),
      spend('refund', '2026-03-12', 2500, 'food', 'refund'),
      spend('mistake', '2026-03-13', -99999, 'food', 'mistake'),
      { op: 'txn-delete', txn: 'mistake' },
      txn('old1', 'old', '2026-01-03', 7000, { payee: 'employer', category: 'income' }),
      { op: 'account-close', key: 'old-close', account: 'old', transfer_account: 'checking' },
      budget('2026-01', 'food', 40000),
      budget('2026-02', 'food', 40000),
      budget('2026-03', 'food', 40000),
      budget('2026-01', 'bills', 120000),
      budget('2026-02', 'bills', 120000),
      budget('2026-03', 'bills', 120000),
      budget('2026-02', 'pets', 5000),
      budget('2026-02', 'savings', 40000),
      budget('2026-03', 'trips', 10000),
      budget('2026-03', 'general', 3000),
      { op: 'budget-carryover', month: '2026-02', category: 'pets', flag: true },
      { op: 'budget-hold', month: '2026-02', amount: 15000 },
      { op: 'payee-merge', target: 'shop', sources: ['shop2'] },
      { op: 'category-delete', category: 'general', transfer: 'food' },
      { op: 'category-delete', category: 'secret' },
      { op: 'reconcile', key: 'adjust', account: 'reserve', statement_balance: 525000 },
    ],
  },
];

module.exports = { changes, queries };
