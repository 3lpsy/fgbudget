import fs from 'node:fs';
const [machineFile, regexFile, outFile] = process.argv.slice(2);
const machine = JSON.parse(fs.readFileSync(machineFile));
machine.regex = JSON.parse(fs.readFileSync(regexFile));
const ported = JSON.parse(fs.readFileSync(new URL('./rules-ported.json', import.meta.url)));
const out = {
  source: 'actualbudget/actual v26.10.0. `machine`: the released @actual-app/api 26.10.0 bundle driving an offline budget, each expected transaction returned by its `rules-run` handler (runRules); `machine.regex` is Node 22 itself, `new RegExp(pattern).test(text)` with both lower-cased as a string condition does. `ported`: the cases of packages/loot-core/src/server/rules/index.test.ts and transactions/transaction-rules.test.ts, rewritten as data.',
  notes: 'All names, ids, dates and amounts are invented. Ids upstream minted during a run read $new<n>. In `machine`, every case also runs `base_rules` (the two schedules\' rules) and the cases share one budget in order, so a payee one case creates exists for the next. `recur.matches` has one digit per date. `regex.patterns[].matches` are indexes into `regex.texts`; `regex.unsupported` holds JavaScript\'s answers for patterns fgbudget refuses and never matches. Ported amounts are integers where upstream\'s tests used fractions.',
  ported, machine,
};
fs.writeFileSync(outFile, JSON.stringify(out, null, 1) + '\n');
