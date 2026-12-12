// The steps that set fgbudget's own API beside the upstream client on one budget: the file
// FGBUDGET_BUDGET_ID names, or the one make-api-budget makes through /api/v1.
'use strict';

const { check, Differences } = require('./check');
const { fgApi, syncGroupOf } = require('./fgapi');
const { seedBudget } = require('./seed');
const compare = require('./compare');

function apiSteps({ api, serverURL, token, readState, writeState }) {
  const budgetId = () => {
    const id = process.env.FGBUDGET_BUDGET_ID || (readState().apiBudget || {}).id;
    check(id, 'no budget: pass its file id to run.sh, or run make-api-budget first');
    return id;
  };

  // A device with nothing on disk downloads the budget and leaves it open.
  async function download(id) {
    await api.downloadBudget(await syncGroupOf(serverURL, token, id));
  }

  return {
    // No client here: the budget is made and edited the way the web UI does it.
    async 'make-api-budget'() {
      const apiBudget = await seedBudget(serverURL, token);
      writeState({ ...readState(), apiBudget });
      console.error(`made "${apiBudget.name}" through /api/v1 as file ${apiBudget.id}`);
    },

    // A fresh device must read exactly what /api/v1 reports.
    async 'read-api-budget'() {
      const fg = fgApi(serverURL, token, budgetId());
      await download(fg.budgetId);
      const client = await compare.readClient(api);
      const diff = new Differences();
      compare.compareAccounts(diff, await fg.get('/accounts'), client);
      compare.compareCategories(diff, await fg.get('/category-groups'), client);
      const listed = await fg.transactions();
      compare.compareTransactions(diff, listed, client);
      const gone = (readState().apiBudget || {}).deletedTransaction;
      if (listed.some(t => t.id === gone)) diff.add(`transaction ${gone}: deleted through /api/v1 and still listed by it`);
      // Every month the client holds a budget sheet for, so carried-over figures are compared too.
      for (const month of await api.getBudgetMonths()) {
        compare.compareMonth(diff, await fg.get(`/months/${month}`), await api.getBudgetMonth(month));
      }
      console.error(`compared ${Object.keys(client.accounts).length} accounts, ${listed.length} transactions`);
      diff.finish();
    },

    // The client writes one transaction; /api/v1 must list it and move exactly two figures by it.
    async 'write-then-api-reads'() {
      const fg = fgApi(serverURL, token, budgetId());
      const date = new Date().toISOString().slice(0, 10);
      const month = date.slice(0, 7);
      const amount = -2345;
      const notes = `written by the upstream client ${Date.now()}`;
      const account = (await fg.get('/accounts')).find(a => a.on_budget && !a.closed);
      check(account, 'the budget has no open on-budget account to write to');
      const group = (await fg.get('/category-groups')).find(g => !g.is_income && g.categories.length > 0);
      check(group, 'the budget has no expense category to write to');
      const category = group.categories[0];
      const spent = async () =>
        (await fg.get(`/months/${month}`)).groups.flatMap(g => g.categories).find(c => c.id === category.id).spent;
      const balance = async () => (await fg.get('/accounts')).find(a => a.id === account.id).balance;
      const before = { spent: await spent(), balance: await balance() };

      await download(fg.budgetId);
      await api.addTransactions(account.id, [{ date, amount, payee_name: 'Harness Kiosk', category: category.id, notes }]);
      await api.sync();
      const written = (await api.getTransactions(account.id, date, date)).find(t => t.notes === notes);
      check(written, 'the upstream client does not hold the transaction it just added');

      const diff = new Differences();
      const listed = (await fg.transactions()).find(t => t.id === written.id);
      if (!listed) {
        diff.add(`transaction ${written.id} (${date}, ${amount}): written and synced by the upstream client, not listed by /api/v1`);
      } else {
        const what = `transaction ${written.id}`;
        diff.same(`${what} date`, listed.date, date);
        diff.same(`${what} account_id`, listed.account_id, account.id);
        diff.same(`${what} amount`, listed.amount, amount);
        diff.same(`${what} payee_id`, listed.payee_id, written.payee);
        diff.same(`${what} payee_name`, listed.payee_name, 'Harness Kiosk');
        diff.same(`${what} category_id`, listed.category_id, category.id);
        diff.same(`${what} notes`, listed.notes, notes);
        diff.same(`${what} cleared`, listed.cleared, !!written.cleared);
      }
      const after = { spent: await spent(), balance: await balance() };
      const moved = (what, was, is) => {
        if (is - was !== amount) {
          diff.add(`${what}: /api/v1 said ${was} before and ${is} after the upstream client wrote ${amount} (moved by ${is - was})`);
        }
      };
      moved(`account ${account.id} "${account.name}" balance`, before.balance, after.balance);
      moved(`month ${month} category ${category.id} "${category.name}" spent`, before.spent, after.spent);
      diff.finish();
    },
  };
}

module.exports = { apiSteps };
