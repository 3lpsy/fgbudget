import fs from 'node:fs';
import { ported, derived } from './import-ported.mjs';
const [machineFile, outFile] = process.argv.slice(2);
const out = {
  source: 'actualbudget/actual v26.10.0. `machine.reconcile`: the released @actual-app/api 26.10.0 bundle on an offline budget, each scenario imported through its `transactions-import` handler (reconcileTransactions) and the stored rows read back. `machine.titles`: packages/loot-core/src/server/accounts/title/index.ts imported unmodified under Node 22. `machine.sorts`: Node 22 itself, Array.prototype.sort with upstream\'s comparator. `ported`: cases of server/accounts/sync.test.ts as data. `derived`: written by hand from reconcileTransactions for options the handler does not pass on, and fgbudget\'s own manual-match pass.',
  notes: 'All names, ids, dates and amounts are invented. `existing` is the account as v_transactions shows it, in that view\'s order, deleted rows last. In `expected`, `after` is the stored row once the import is applied; `ported` and `derived` list only the columns that are checked. A payee reads `payee:<name>` when the import created it. Every incoming row of `machine` carries a `sort_order`, which upstream keeps and which tells the rows apart.',
  machine: JSON.parse(fs.readFileSync(machineFile)), ported, derived,
};
fs.writeFileSync(outFile, JSON.stringify(out, null, 1) + '\n');
