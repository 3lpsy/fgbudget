// Invented data only. Values are the encoded strings a message carries.
export const BASE = Date.UTC(2026, 2, 5, 14, 22, 7, 123);
export const LOCAL = 'a1b2c3d4e5f60718';
const A = '1111aaaa2222bbbb';
const B = '9999cccc8888dddd';

const iso = (off, counter, node) =>
  new Date(BASE + off).toISOString() + '-' + ('0000' + counter.toString(16).toUpperCase()).slice(-4) + '-' + node;
const m = (off, counter, node, dataset, row, column, value) =>
  ({ timestamp: iso(off, counter, node), dataset, row, column, value });
const recv = (now, messages, extra = {}) => ({ kind: 'receive', now: BASE + now, messages, ...extra });
const emit = (now, changes) => ({ kind: 'emit', now: BASE + now, changes });

const ACCT = '4f0c2a9e-7b1d-4c3a-9e5f-0a1b2c3d4e01';
const ACCT2 = '4f0c2a9e-7b1d-4c3a-9e5f-0a1b2c3d4e02';
const PAYEE = '7a9d3b1c-2e4f-4a6b-8c0d-1e2f3a4b5c01';
const GROUP = '2b4d6f80-1a3c-4e5f-9a7b-6c5d4e3f2a01';
const CAT = '9c8b7a6d-5e4f-4321-8a9b-0c1d2e3f4a01';
const TX = 'e1d2c3b4-a596-4877-b6a5-d4c3b2a1f001';
const ZB = '202603-' + CAT;

const createRows = [
  m(0, 0, A, 'accounts', ACCT, 'name', 'S:Everyday'),
  m(0, 1, A, 'accounts', ACCT, 'offbudget', 'N:0'),
  m(0, 2, A, 'accounts', ACCT, 'closed', 'N:0'),
  m(0, 3, A, 'accounts', ACCT, 'sort_order', 'N:16384'),
  m(0, 4, A, 'payees', PAYEE, 'name', 'S:Corner Shop'),
  m(0, 5, A, 'payee_mapping', PAYEE, 'targetId', 'S:' + PAYEE),
  m(0, 6, A, 'category_groups', GROUP, 'name', 'S:Household'),
  m(0, 7, A, 'category_groups', GROUP, 'is_income', 'N:0'),
  m(0, 8, A, 'categories', CAT, 'name', 'S:Groceries'),
  m(0, 9, A, 'categories', CAT, 'cat_group', 'S:' + GROUP),
  m(0, 10, A, 'categories', CAT, 'sort_order', 'N:16384.5'),
  m(0, 11, A, 'category_mapping', CAT, 'transferId', 'S:' + CAT),
  m(1, 0, A, 'transactions', TX, 'acct', 'S:' + ACCT),
  m(1, 1, A, 'transactions', TX, 'amount', 'N:-4599'),
  m(1, 2, A, 'transactions', TX, 'date', 'N:20260305'),
  m(1, 3, A, 'transactions', TX, 'description', 'S:' + PAYEE),
  m(1, 4, A, 'transactions', TX, 'category', 'S:' + CAT),
  m(1, 5, A, 'transactions', TX, 'notes', 'S:weekly shop'),
  m(1, 6, A, 'transactions', TX, 'cleared', 'N:1'),
  m(2, 0, A, 'notes', ACCT, 'note', 'S:joint account'),
  m(2, 1, A, 'zero_budgets', ZB, 'month', 'N:202603'),
  m(2, 2, A, 'zero_budgets', ZB, 'category', 'S:' + CAT),
  m(2, 3, A, 'zero_budgets', ZB, 'amount', 'N:35000'),
  m(2, 4, A, 'preferences', 'budgetType', 'value', 'S:envelope'),
  m(2, 5, A, 'schedules_next_date', 'c0ffee00-0000-4000-8000-000000000001', 'local_next_date', 'N:20260401'),
];

const nameA = m(1000, 0, A, 'accounts', ACCT, 'name', 'S:Named by A');
const nameB = m(2000, 0, B, 'accounts', ACCT, 'name', 'S:Named by B');
const tieA = m(3000, 0, A, 'accounts', ACCT, 'mask', 'S:1111');
const tieB = m(3000, 0, B, 'accounts', ACCT, 'mask', 'S:9999');
const base = m(0, 0, A, 'accounts', ACCT, 'offbudget', 'N:0');

export const scenarios = [
  { name: 'create_rows_across_tables',
    about: 'First messages create rows with column defaults; later ones update them.',
    steps: [recv(5000, createRows)] },
  { name: 'split_batches',
    about: 'The same messages in three applies. Rows, log and trie equal create_rows_across_tables.',
    same_state_as: 'create_rows_across_tables',
    steps: [recv(5000, createRows.slice(0, 7)), recv(5000, createRows.slice(7, 19)), recv(5000, createRows.slice(19))] },
  { name: 'split_batches_out_of_order',
    about: 'The same messages again, later ones delivered first.',
    same_state_as: 'create_rows_across_tables',
    steps: [recv(5000, createRows.slice(12).reverse()), recv(5000, createRows.slice(0, 12).reverse())] },
  { name: 'concurrent_edit_a_then_b',
    about: 'Two nodes set the same cell; the later timestamp wins. Equal timestamps but for the node: the greater node wins.',
    steps: [recv(5000, [base]), recv(5000, [nameA, tieA]), recv(5000, [nameB, tieB])] },
  { name: 'concurrent_edit_b_then_a',
    about: 'The same edits in the other order: the older arrivals are logged and counted but change no cell.',
    same_state_as: 'concurrent_edit_a_then_b',
    steps: [recv(5000, [base]), recv(5000, [nameB, tieB]), recv(5000, [nameA, tieA])] },
  { name: 'concurrent_edit_one_batch',
    about: 'Both edits in one batch, unsorted.',
    same_state_as: 'concurrent_edit_a_then_b',
    steps: [recv(5000, [tieB, nameB, base, nameA, tieA])] },
  { name: 'late_message',
    about: 'A message older than the stored value of its cell, and one for a row that only an old message names.',
    steps: [
      recv(9000, [m(8000, 0, A, 'payees', PAYEE, 'name', 'S:New name'), m(8000, 1, A, 'payees', PAYEE, 'favorite', 'N:1')]),
      recv(9000, [m(4000, 0, B, 'payees', PAYEE, 'name', 'S:Old name'), m(4000, 1, B, 'payees', PAYEE, 'learn_categories', 'N:0')]),
    ] },
  { name: 'duplicates',
    about: 'A batch delivered twice, then again mixed with one new message: only the new one counts.',
    steps: [
      recv(5000, createRows.slice(0, 4)),
      recv(5000, createRows.slice(0, 4)),
      recv(5000, [createRows[1], m(3000, 0, B, 'accounts', ACCT, 'closed', 'N:1'), createRows[3]]),
    ] },
  { name: 'tombstone',
    about: 'A delete is tombstone = 1; the row stays. A later edit of a tombstoned row still applies.',
    steps: [
      recv(5000, createRows.slice(0, 5)),
      recv(5000, [m(3000, 0, B, 'accounts', ACCT, 'tombstone', 'N:1'), m(3000, 1, B, 'payees', PAYEE, 'tombstone', 'N:1')]),
      recv(5000, [m(4000, 0, A, 'accounts', ACCT, 'name', 'S:Renamed after delete')]),
    ] },
  { name: 'unknown_table_and_column',
    about: 'Schema this release lacks: logged and counted, kept in messages_pending, newest per cell.',
    steps: [
      recv(5000, [
        m(0, 0, A, 'future_things', 'f-1', 'label', 'S:from a newer client'),
        m(0, 1, A, 'accounts', ACCT, 'future_column', 'N:7'),
        m(0, 2, A, 'accounts', ACCT, 'name', 'S:Known column after an unknown one'),
        m(0, 3, A, 'accounts', ACCT2, 'future_column', 'N:8'),
      ]),
      recv(5000, [
        m(1000, 0, B, 'accounts', ACCT, 'future_column', 'N:9'),
        m(-1000, 0, B, 'future_things', 'f-1', 'label', 'S:older, logged, not kept'),
        m(1000, 1, B, 'schedules_json_paths', 's-1', 'payee', 'S:$.x'),
      ]),
    ] },
  { name: 'unknown_value_format',
    about: 'A value tag from a newer client defers the message whole, even to a known column.',
    steps: [recv(5000, [
      m(0, 0, A, 'accounts', ACCT, 'name', 'S:Before'),
      m(0, 1, A, 'accounts', ACCT, 'name', 'N16:ff'),
      m(0, 2, A, 'accounts', ACCT2, 'name', 'B:1'),
      m(0, 3, A, 'accounts', ACCT2, 'mask', ''),
    ])] },
  { name: 'hostile_identifiers',
    about: 'Names that are not identifiers of this schema are data: deferred, never executed.',
    steps: [recv(5000, [
      m(0, 0, A, 'accounts"; DROP TABLE accounts; --', 'x', 'name', 'S:a'),
      m(0, 1, A, 'accounts', ACCT, 'name" = \'x\', "tombstone', 'N:1'),
      m(0, 2, A, 'accounts', ACCT, 'name', 'S:Still here'),
      m(0, 3, A, 'accounts', ACCT, '', 'S:empty column'),
      m(0, 4, A, '', ACCT, 'name', 'S:empty table'),
      m(0, 5, A, 'ACCOUNTS', ACCT2, 'NAME', 'S:case'),
    ])] },
  { name: 'prefs',
    about: 'The prefs dataset is metadata.json, not a table: logged, and the value handed back.',
    steps: [
      recv(5000, [m(2000, 0, A, 'prefs', 'budgetName', 'value', 'S:Household 2026')]),
      recv(5000, [m(1000, 0, B, 'prefs', 'budgetName', 'value', 'S:Older name')]),
      recv(5000, [m(3000, 0, B, 'prefs', 'budgetName', 'value', 'S:Newest name'), m(3000, 1, B, 'prefs', 'someFutureKey', 'value', 'N:3'), m(3000, 2, B, 'prefs', 'unknownFormat', 'value', 'Z:1')]),
    ] },
  { name: 'legacy_spreadsheet_cells',
    about: 'A dropped dataset: logged and counted, neither applied nor pending.',
    steps: [recv(5000, [m(0, 0, A, 'spreadsheet_cells', 'budget202603!buffered', 'expr', 'S:=0')])] },
  { name: 'value_types',
    about: 'Each encoded type, and how a value lands in columns of each declared type.',
    steps: [recv(5000, [
      m(0, 0, A, 'accounts', ACCT, 'name', '0:'),
      m(0, 1, A, 'accounts', ACCT, 'balance_current', 'N:0'),
      m(0, 2, A, 'accounts', ACCT, 'balance_available', 'N:-1'),
      m(0, 3, A, 'accounts', ACCT, 'balance_limit', 'N:9007199254740991'),
      m(0, 4, A, 'accounts', ACCT, 'sort_order', 'N:12.5'),
      m(0, 5, A, 'accounts', ACCT, 'mask', 'S:'),
      m(0, 6, A, 'accounts', ACCT, 'official_name', 'S:Ünïcode "quoted" \'single\' S:N:0: 預金\nline two'),
      m(0, 7, A, 'accounts', ACCT, 'account_id', 'N:5'),
      m(0, 8, A, 'accounts', ACCT, 'offbudget', 'S:42'),
      m(0, 9, A, 'accounts', ACCT, 'closed', 'S:not a number'),
      m(0, 10, A, 'accounts', ACCT, 'tombstone', 'N:0.5'),
      m(0, 11, A, 'accounts', ACCT2, 'sort_order', 'N:0.1'),
      m(0, 12, A, 'accounts', ACCT2, 'balance_current', 'N:1e+21'),
      m(0, 13, A, 'accounts', ACCT2, 'balance_available', 'N:1.5e-7'),
      m(0, 14, A, 'accounts', ACCT2, 'balance_limit', 'N:12abc'),
      m(0, 15, A, 'accounts', ACCT2, 'name', 'N:'),
      m(0, 16, A, 'accounts', ACCT2, 'mask', '0:ignored'),
      m(0, 17, A, 'accounts', ACCT2, 'official_name', 'N:-0'),
      m(0, 18, A, 'categories', CAT, 'hidden', 'N:1'),
      m(0, 19, A, 'categories', CAT, 'template_settings', 'S:{"source":"notes"}'),
      m(0, 20, A, 'categories', CAT, 'goal_def', 'N:3'),
      m(0, 21, A, 'notes', 'n-1', 'note', 'N:2.50'),
      m(0, 22, A, 'transactions', TX, 'amount', 'N:Infinity'),
      m(0, 23, A, 'transactions', TX, 'date', 'N:  20260305'),
      m(0, 24, A, 'transactions', TX, 'sort_order', 'N:1773411727123'),
    ])] },
  { name: 'clock_behind_wall',
    about: 'Messages older than wall time: the clock takes wall time, counter 0.',
    steps: [recv(60000, [m(0, 3, A, 'accounts', ACCT, 'name', 'S:x')]), recv(60000, [m(1, 3, B, 'accounts', ACCT, 'name', 'S:y')])] },
  { name: 'clock_ahead_of_wall',
    about: 'A message ahead of wall time but within the drift: the clock takes its time and counter + 1, and a second batch counts on.',
    steps: [
      recv(0, [m(120000, 7, A, 'accounts', ACCT, 'name', 'S:x'), m(119000, 9, A, 'accounts', ACCT, 'mask', 'S:1')]),
      recv(10, [m(120000, 2, B, 'accounts', ACCT, 'closed', 'N:0')]),
      recv(20, [m(50, 0, B, 'accounts', ACCT, 'offbudget', 'N:0')]),
    ] },
  { name: 'clock_drift',
    about: 'A message more than five minutes ahead of wall time. Upstream refuses the batch with clock-drift; the expectation here is applyMessages without the clock merge.',
    steps: [recv(0, [m(300001, 0, A, 'accounts', ACCT, 'name', 'S:from the future')], { without_recv: true })] },
  { name: 'emit_insert_update_delete',
    about: 'Local changes: one message per column, each with its own send(); a delete is tombstone = 1.',
    steps: [
      emit(1000, [{ op: 'insert', table: 'accounts', id: ACCT, columns: [['name', 'S:Savings'], ['offbudget', 'N:0'], ['closed', 'N:0'], ['sort_order', 'N:32768'], ['account_group_id', '0:']] }]),
      emit(1000, [{ op: 'insert', table: 'payees', id: PAYEE, columns: [['name', 'S:Landlord']] }, { op: 'insert', table: 'payee_mapping', id: PAYEE, columns: [['targetId', 'S:' + PAYEE]] }]),
      emit(2000, [{ op: 'update', table: 'accounts', id: ACCT, columns: [['name', 'S:Rainy day'], ['sort_order', 'N:8192.25']] }]),
      emit(2000, [{ op: 'delete', table: 'payees', id: PAYEE }]),
      emit(2000, [{ op: 'pref', key: 'budgetName', value: 'S:Renamed by the server' }]),
    ] },
  { name: 'emit_after_receive',
    about: 'send() after recv(): the local clock is past every message it has seen, so a local edit wins.',
    steps: [
      recv(0, [m(90000, 4, A, 'accounts', ACCT, 'name', 'S:From a client ahead of the server')]),
      emit(10, [{ op: 'update', table: 'accounts', id: ACCT, columns: [['name', 'S:Server edit']] }]),
      recv(20, [m(80000, 0, B, 'accounts', ACCT, 'name', 'S:Late and older')]),
      emit(200000, [{ op: 'update', table: 'accounts', id: ACCT, columns: [['mask', 'S:0042']] }]),
    ] },
];
