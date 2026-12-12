// Invented budgets. Steps run in order through the client; transactions come first because the
// client only creates budget months from three months before the earliest transaction.
'use strict';

// Earliest transaction in every scenario is in 2026-01, so the client's first month is 2025-10.
const FIRST_MONTH = '2025-10';
const LAST_MONTH = '2026-08';

const checking = { key: 'checking', name: 'Checking' };
const savings = { key: 'savings', name: 'Savings' };
const brokerage = { key: 'brokerage', name: 'Brokerage', offbudget: true };

const living = (extra = []) => ({
  key: 'living',
  name: 'Living',
  categories: [{ key: 'food', name: 'Food' }, { key: 'rent', name: 'Rent' }, { key: 'fun', name: 'Fun' }, ...extra],
});

const pay = (date, amount, notes) => ['txn', 'checking', date, amount, 'income', { payee: 'Acme Payroll', notes }];
const spend = (date, amount, category, notes, account = 'checking') => ['txn', account, date, amount, category, { notes }];

const scenarios = [
  {
    name: 'income-to-budget',
    covers: 'income, a starting balance, to budget, months with no budget row',
    accounts: [checking],
    groups: [living()],
    steps: [
      ['txn', 'checking', '2026-01-01', 50000, 'starting-balances', { payee: 'Starting Balance', notes: 'start' }],
      pay('2026-01-05', 300000, 'pay1'),
      pay('2026-03-05', 300000, 'pay3'),
      ['budget', '2026-01', 'food', 40000],
      ['budget', '2026-01', 'rent', 120000],
      ['budget', '2026-03', 'rent', 120000],
    ],
  },
  {
    name: 'overbudgeted',
    covers: 'budgeting more than is available, negative to budget carried forward',
    accounts: [checking],
    groups: [living()],
    steps: [
      pay('2026-01-05', 100000, 'pay1'),
      pay('2026-03-05', 20000, 'pay3'),
      ['budget', '2026-01', 'food', 30000],
      ['budget', '2026-01', 'rent', 120000],
      ['budget', '2026-02', 'food', 10000],
    ],
  },
  {
    name: 'spend-within-and-over',
    covers: 'spending under and over a category without rollover; positive balances carry, overspending is charged to next month',
    accounts: [checking],
    groups: [living()],
    steps: [
      pay('2026-01-05', 200000, 'pay1'),
      spend('2026-01-10', -25000, 'food', 'f1'),
      spend('2026-01-12', -18000, 'fun', 'u1'),
      spend('2026-02-10', -45000, 'food', 'f2'),
      spend('2026-03-10', -90000, 'food', 'f3'),
      spend('2026-04-02', -5000, 'rent', 'r4'),
      ['budget', '2026-01', 'food', 40000],
      ['budget', '2026-01', 'fun', 10000],
      ['budget', '2026-02', 'food', 40000],
      ['budget', '2026-03', 'food', 40000],
    ],
  },
  {
    name: 'rollover-overspending',
    covers: 'the carryover flag: on from the start, on from a later month, switched off again, and on with a positive balance',
    accounts: [checking],
    groups: [living()],
    steps: [
      pay('2026-01-05', 300000, 'pay1'),
      spend('2026-01-10', -50000, 'food', 'f1'),
      spend('2026-01-11', -15000, 'fun', 'u1'),
      spend('2026-02-10', -45000, 'food', 'f2'),
      spend('2026-02-11', -15000, 'fun', 'u2'),
      spend('2026-03-10', -45000, 'food', 'f3'),
      spend('2026-03-11', -15000, 'fun', 'u3'),
      spend('2026-04-10', -10000, 'food', 'f4'),
      spend('2026-05-10', -1000, 'fun', 'u5'),
      ['budget', '2026-01', 'food', 40000],
      ['budget', '2026-01', 'fun', 10000],
      ['budget', '2026-01', 'rent', 120000],
      ['budget', '2026-02', 'food', 40000],
      ['budget', '2026-02', 'fun', 10000],
      ['budget', '2026-03', 'food', 40000],
      ['budget', '2026-04', 'fun', 5000],
      ['carryover', '2026-01', 'food', true],
      ['carryover', '2026-01', 'rent', true],
      ['carryover', '2026-02', 'fun', true],
      ['carryover', '2026-04', 'food', false],
      ['carryover', '2026-06', 'fun', false],
    ],
  },
  {
    name: 'six-month-chain',
    covers: 'six months in a row of income, budgets, spending, one hold and one rollover category',
    accounts: [checking, savings],
    groups: [living(), { key: 'bills', name: 'Bills', categories: [{ key: 'power', name: 'Power' }, { key: 'phone', name: 'Phone' }] }],
    steps: [
      ...[1, 2, 3, 4, 5, 6].flatMap(m => {
        const mm = `2026-0${m}`;
        return [
          pay(`${mm}-01`, 250000 + m * 1000, `pay${m}`),
          spend(`${mm}-03`, -120000, 'rent', `r${m}`),
          spend(`${mm}-08`, -30000 - m * 2500, 'food', `f${m}`),
          spend(`${mm}-15`, -9000 + (m % 2) * 4000, 'power', `p${m}`, 'savings'),
          spend(`${mm}-20`, -4000 * (m % 3), 'fun', `u${m}`),
        ];
      }),
      ...[1, 2, 3, 4, 5, 6].flatMap(m => {
        const mm = `2026-0${m}`;
        return [
          ['budget', mm, 'rent', 120000],
          ['budget', mm, 'food', 40000],
          ['budget', mm, 'power', 7000],
          ['budget', mm, 'phone', 3000],
          ['budget', mm, 'fun', m % 2 ? 6000 : 0],
        ];
      }),
      ['carryover', '2026-02', 'power', true],
      ['hold', '2026-03', 20000],
    ],
  },
  {
    name: 'income-categories-off-budget',
    covers: 'two income categories, income and spending in an off-budget account, an uncategorized transaction',
    accounts: [checking, brokerage],
    groups: [living(), { key: 'income-group', name: 'Income', categories: [{ key: 'salary', name: 'Salary' }] }],
    steps: [
      ['txn', 'checking', '2026-01-05', 200000, 'salary', { payee: 'Acme Payroll', notes: 'sal1' }],
      pay('2026-01-20', 15000, 'side1'),
      ['txn', 'brokerage', '2026-01-21', 70000, 'income', { payee: 'Fund Dividend', notes: 'div1' }],
      ['txn', 'brokerage', '2026-01-22', -6000, 'food', { notes: 'offfood' }],
      spend('2026-01-23', -8000, null, 'uncat'),
      ['txn', 'checking', '2026-02-05', 200000, 'salary', { payee: 'Acme Payroll', notes: 'sal2' }],
      ['txn', 'checking', '2026-02-06', -2500, 'salary', { payee: 'Acme Payroll', notes: 'clawback' }],
      spend('2026-02-10', -30000, 'food', 'f2'),
      ['budget', '2026-01', 'food', 30000],
      ['budget', '2026-02', 'food', 30000],
    ],
  },
  {
    name: 'transfers',
    covers: 'a transfer between on-budget accounts, transfers to an off-budget account with and without a category, and one back',
    accounts: [checking, savings, brokerage],
    groups: [living([{ key: 'invest', name: 'Investing' }])],
    steps: [
      pay('2026-01-05', 300000, 'pay1'),
      ['txn', 'checking', '2026-01-10', -50000, null, { transfer: 'savings', notes: 'tosave' }],
      ['txn', 'checking', '2026-01-15', -40000, 'invest', { transfer: 'brokerage', notes: 'toinvest' }],
      ['txn', 'savings', '2026-02-15', -10000, null, { transfer: 'brokerage', notes: 'uncatinvest' }],
      ['txn', 'brokerage', '2026-03-15', -7000, null, { transfer: 'checking', notes: 'back' }],
      ['budget', '2026-01', 'invest', 40000],
      ['budget', '2026-02', 'invest', 40000],
    ],
  },
  {
    name: 'hidden',
    covers: 'a hidden category in a visible group and a whole hidden group still count',
    accounts: [checking],
    groups: [
      living([{ key: 'old', name: 'Old Hobby', hidden: true }]),
      { key: 'retired', name: 'Retired', hidden: true, categories: [{ key: 'club', name: 'Club' }] },
    ],
    steps: [
      pay('2026-01-05', 100000, 'pay1'),
      spend('2026-01-10', -3000, 'old', 'o1'),
      spend('2026-01-11', -9000, 'club', 'c1'),
      spend('2026-02-11', -2000, 'club', 'c2'),
      ['budget', '2026-01', 'old', 5000],
      ['budget', '2026-01', 'club', 4000],
      ['budget', '2026-01', 'food', 20000],
      ['budget', '2026-02', 'club', 4000],
      ['update-category', 'fun', { name: 'Fun', hidden: true }],
    ],
  },
  {
    name: 'split',
    covers: 'split transactions: parts in two categories, a part with no category, a split income',
    accounts: [checking],
    groups: [living()],
    steps: [
      pay('2026-01-05', 100000, 'pay1'),
      ['txn', 'checking', '2026-01-09', -12000, null, { notes: 'mart', split: [[-7000, 'food'], [-5000, 'fun']] }],
      ['txn', 'checking', '2026-02-09', -9000, null, { notes: 'mart2', split: [[-6000, 'food'], [-3000, null]] }],
      ['txn', 'checking', '2026-02-12', 30000, null, { notes: 'mixed', payee: 'Acme Payroll', split: [[25000, 'income'], [5000, 'food']] }],
      ['budget', '2026-01', 'food', 10000],
      ['budget', '2026-01', 'fun', 5000],
      ['budget', '2026-02', 'food', 10000],
    ],
  },
  {
    name: 'refunds',
    covers: 'positive amounts in expense categories: a refund after spending, a month with net positive spent, a refund with no budget',
    accounts: [checking],
    groups: [living()],
    steps: [
      pay('2026-01-05', 100000, 'pay1'),
      spend('2026-01-10', -30000, 'food', 'f1'),
      spend('2026-01-20', 5000, 'food', 'back1'),
      spend('2026-02-03', 12000, 'food', 'back2'),
      spend('2026-02-04', 2500, 'fun', 'back3'),
      spend('2026-03-04', -4000, 'fun', 'u3'),
      ['budget', '2026-01', 'food', 20000],
    ],
  },
  {
    name: 'hold-for-next-month',
    covers: 'holding part of to budget, holding more than is there, adding to a hold, resetting one',
    accounts: [checking],
    groups: [living()],
    steps: [
      pay('2026-01-05', 300000, 'pay1'),
      pay('2026-02-05', 100000, 'pay2'),
      pay('2026-04-05', 100000, 'pay4'),
      ['budget', '2026-01', 'rent', 120000],
      ['budget', '2026-02', 'rent', 120000],
      ['hold', '2026-01', 50000],
      ['hold', '2026-01', 25000],
      ['hold', '2026-02', 900000],
      ['hold', '2026-04', 30000],
      ['reset-hold', '2026-04'],
      ['hold', '2026-05', 1000],
    ],
  },
  {
    name: 'auto-hold',
    covers: "an income category with the flag the app calls auto hold, and a manual hold overriding it for one month",
    accounts: [checking],
    groups: [living(), { key: 'income-group', name: 'Income', categories: [{ key: 'salary', name: 'Salary' }] }],
    steps: [
      ['txn', 'checking', '2026-01-05', 200000, 'salary', { payee: 'Acme Payroll', notes: 'sal1' }],
      pay('2026-01-06', 10000, 'side1'),
      ['txn', 'checking', '2026-02-05', 200000, 'salary', { payee: 'Acme Payroll', notes: 'sal2' }],
      ['txn', 'checking', '2026-03-05', 200000, 'salary', { payee: 'Acme Payroll', notes: 'sal3' }],
      ['txn', 'checking', '2026-04-05', 200000, 'salary', { payee: 'Acme Payroll', notes: 'sal4' }],
      ['budget', '2026-02', 'rent', 120000],
      ['budget', '2026-03', 'rent', 120000],
      ['auto-hold', '2026-02', 'salary', true],
      ['hold', '2026-03', 40000],
      ['auto-hold', '2026-05', 'salary', false],
    ],
  },
  {
    name: 'negative-and-zero',
    covers: 'a negative budget, an explicit zero budget, a zero-amount transaction, negative income, to budget of exactly zero',
    accounts: [checking],
    groups: [living()],
    steps: [
      pay('2026-01-05', 50000, 'pay1'),
      pay('2026-02-05', -20000, 'reversal'),
      spend('2026-01-10', 0, 'food', 'zero'),
      spend('2026-02-10', -10000, 'fun', 'u2'),
      ['budget', '2026-01', 'food', 60000],
      ['budget', '2026-01', 'fun', -10000],
      ['budget', '2026-02', 'food', -30000],
      ['budget', '2026-02', 'rent', 0],
      ['budget', '2026-03', 'food', -30000],
    ],
  },
  {
    name: 'deleted-rows',
    covers: 'a deleted transaction, a category deleted into another (its spending and budgets move), a category deleted outright',
    accounts: [checking],
    groups: [living([{ key: 'gym', name: 'Gym' }, { key: 'misc', name: 'Misc' }])],
    steps: [
      pay('2026-01-05', 200000, 'pay1'),
      spend('2026-01-10', -20000, 'food', 'f1'),
      spend('2026-01-11', -7000, 'food', 'mistake'),
      spend('2026-01-12', -6000, 'gym', 'g1'),
      spend('2026-02-12', -6000, 'gym', 'g2'),
      spend('2026-02-13', -1500, 'misc', 'm2'),
      ['budget', '2026-01', 'food', 25000],
      ['budget', '2026-01', 'gym', 5000],
      ['budget', '2026-01', 'fun', 2000],
      ['budget', '2026-02', 'gym', 5000],
      ['budget', '2026-01', 'misc', 3000],
      ['carryover', '2026-01', 'gym', true],
      ['delete-txn', 'mistake'],
      ['delete-category', 'gym', 'fun'],
      ['delete-category', 'misc', null],
    ],
  },
  {
    name: 'rows-before-first-month',
    covers: 'budget rows and a rollover flag dated before the first month the client builds are ignored',
    accounts: [checking],
    groups: [living()],
    steps: [
      pay('2026-01-05', 100000, 'pay1'),
      spend('2026-01-10', -15000, 'food', 'f1'),
      ['budget', '2025-08', 'food', 70000],
      ['budget', '2025-09', 'food', 90000],
      ['budget', '2025-10', 'food', 10000],
      ['budget', '2025-12', 'fun', 2500],
    ],
  },
  {
    name: 'unbudgeted-spending',
    covers: 'spending with no budget row at all, month after month, and a late switch to rollover',
    accounts: [checking],
    groups: [living()],
    steps: [
      spend('2026-01-10', -10000, 'food', 'f1'),
      spend('2026-02-10', -10000, 'food', 'f2'),
      spend('2026-03-10', -10000, 'food', 'f3'),
      spend('2026-04-10', -10000, 'food', 'f4'),
      pay('2026-05-05', 100000, 'pay5'),
      ['carryover', '2026-03', 'food', true],
    ],
  },
];

module.exports = { scenarios, FIRST_MONTH, LAST_MONTH };
