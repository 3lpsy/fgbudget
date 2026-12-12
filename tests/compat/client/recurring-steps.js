// Recurring items beside the upstream client: an item made and changed through /api/v1 must be
// the schedule a client reads, and a schedule a client makes must be an item /api/v1 lists.
'use strict';

const { check, Differences } = require('./check');
const { fgApi, syncGroupOf } = require('./fgapi');

function recurringSteps({ api, serverURL, token, budgetId }) {
  // A fresh device with the budget open, and /api/v1 on the same file; null while it is off.
  async function open() {
    const fg = fgApi(serverURL, token, budgetId());
    if (!(await fg.get('/recurring/summary')).enabled) {
      console.error('skipped: the server has recurring items off ([recurring] enabled)');
      return null;
    }
    await api.downloadBudget(await syncGroupOf(serverURL, token, fg.budgetId));
    return fg;
  }

  const scheduleOf = async id => (await api.getSchedules()).find(s => s.id === id);

  return {
    async 'recurring-api-then-client'() {
      const fg = await open();
      if (!fg) return;
      const date = new Date().toISOString().slice(0, 10);
      const account = (await fg.get('/accounts')).find(a => a.on_budget && !a.closed);
      check(account, 'the budget has no open on-budget account');
      const charge = await fg.create('/transactions', {
        date, account_id: account.id, payee_name: 'Harness Streaming', category_id: null,
        amount: -1299, notes: '', cleared: true, transfer_account_id: null, splits: [],
      });
      const { item } = await fg.create('/recurring/items', { transaction_id: charge.id, cadence: 'monthly' });
      await api.sync();

      const diff = new Differences();
      const schedule = await scheduleOf(item.id);
      check(schedule, `item ${item.id}: made through /api/v1, no schedule the upstream client reads`);
      diff.same(`item ${item.id} payee`, item.payee_id, schedule.payee);
      diff.same(`item ${item.id} account`, item.account_id, schedule.account);
      diff.same(`item ${item.id} amount`, item.amount, schedule.amount);
      diff.same(`item ${item.id} next date`, item.next_due, schedule.next_date);
      diff.same(`item ${item.id} frequency`, 'monthly', schedule.date && schedule.date.frequency);
      diff.same(`item ${item.id} completed`, false, !!schedule.completed);
      const linked = (await api.getTransactions(account.id, date, date)).find(t => t.id === charge.id);
      diff.same(`transaction ${charge.id} schedule`, item.id, linked && linked.schedule);

      await fg.patch(`/recurring/items/${item.id}`, { status: 'cancelled', amount: -1499 });
      await api.sync();
      const cancelled = await scheduleOf(item.id);
      diff.same(`item ${item.id} completed once cancelled`, true, !!(cancelled && cancelled.completed));
      diff.same(`item ${item.id} amount once changed`, -1499, cancelled && cancelled.amount);

      await fg.remove(`/recurring/items/${item.id}`);
      await api.sync();
      if (await scheduleOf(item.id)) diff.add(`item ${item.id}: deleted through /api/v1, still a schedule`);
      const unlinked = (await api.getTransactions(account.id, date, date)).find(t => t.id === charge.id);
      diff.same(`transaction ${charge.id} schedule once deleted`, null, (unlinked && unlinked.schedule) || null);
      diff.finish();
    },

    async 'recurring-client-then-api'() {
      const fg = await open();
      if (!fg) return;
      const account = (await api.getAccounts()).find(a => !a.offbudget && !a.closed);
      check(account, 'the client finds no open on-budget account');
      const payee = await api.createPayee({ name: `Harness Landlord ${Date.now()}` });
      const start = new Date().toISOString().slice(0, 8) + '05';
      const id = await api.createSchedule({
        name: `Harness rent ${Date.now()}`, posts_transaction: false, payee, account: account.id,
        amount: -150000, amountOp: 'is',
        date: { start, frequency: 'monthly', interval: 1, patterns: [], skipWeekend: false, weekendSolveMode: 'after', endMode: 'never' },
      });
      await api.sync();

      const diff = new Differences();
      const made = await scheduleOf(id);
      const { item } = await fg.get(`/recurring/items/${id}`);
      diff.same(`schedule ${id} origin`, item.origin, 'client');
      diff.same(`schedule ${id} cadence`, item.cadence, 'monthly');
      diff.same(`schedule ${id} amount`, item.amount, -150000);
      diff.same(`schedule ${id} payee`, item.payee_id, payee);
      diff.same(`schedule ${id} account`, item.account_id, account.id);
      diff.same(`schedule ${id} next date`, item.next_due, made && made.next_date);

      await api.deleteSchedule(id);
      await api.sync();
      const page = await fg.get('/recurring/items/page', { size: 500 });
      if (page.items.some(listed => listed.id === id)) diff.add(`schedule ${id}: deleted by the client, still listed by /api/v1`);
      diff.finish();
    },

    async 'recurring-detected-then-client'() {
      const fg = await open();
      if (!fg) return;
      // A bill on the 1st whose latest charge posted early, on last month's last day.
      const now = new Date();
      const day = (back, date) => new Date(Date.UTC(now.getUTCFullYear(), now.getUTCMonth() - back, date)).toISOString().slice(0, 10);
      const dates = [day(3, 1), day(2, 1), day(1, 1), day(0, 0)];
      const due = day(-1, 1);
      const account = (await fg.get('/accounts')).find(a => a.on_budget && !a.closed);
      check(account, 'the budget has no open on-budget account');
      const payeeName = `Harness Rent ${Date.now()}`;
      for (const date of dates) {
        await fg.create('/transactions', {
          date, account_id: account.id, payee_name: payeeName, category_id: null,
          amount: -123400, notes: '', cleared: true, transfer_account_id: null, splits: [],
        });
      }
      await fg.post('/recurring/scan', {});
      const found = (await fg.get('/recurring/suggestions/page', { size: 500 })).items.find(s => s.payee === payeeName);
      check(found, `scan found no series for ${payeeName} on ${dates.join(', ')}`);
      const diff = new Differences();
      diff.same(`suggestion ${found.id} next date`, due, found.next_due);
      const decided = await fg.post('/recurring/suggestions/decide', { ids: [found.id], action: 'confirm' });
      const id = decided.undo && decided.undo.item_ids[0];
      check(id, `suggestion ${found.id}: confirmed, no item`);
      await api.sync();

      const schedule = await scheduleOf(id);
      check(schedule, `item ${id}: confirmed through /api/v1, no schedule the upstream client reads`);
      diff.same(`item ${id} next date`, due, schedule.next_date);
      diff.same(`item ${id} patterns`, '[]', JSON.stringify(schedule.date && schedule.date.patterns));
      // The client works the next date out again from today, with upstream's own recurrence.
      await api.updateSchedule(id, { name: `Harness detected ${Date.now()}` }, true);
      diff.same(`item ${id} next date as the client works it out`, due, (await scheduleOf(id)).next_date);
      await fg.remove(`/recurring/items/${id}`);
      await api.sync();
      diff.finish();
    },
  };
}

module.exports = { recurringSteps };
