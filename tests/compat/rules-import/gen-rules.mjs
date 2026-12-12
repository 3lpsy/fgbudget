import { open, log, stored, placeholders, shape } from './lib.mjs';
const [dir, outFile] = process.argv.slice(2);
import fs from 'node:fs';
const { api, db, send } = await open(dir, 'rules');

// World
const on = await api.createAccount({ name: 'Checking' }, 0);
const off = await api.createAccount({ name: 'Brokerage', offbudget: true }, 0);
const gUsual = await api.createCategoryGroup({ name: 'Usual' });
const gBills = await api.createCategoryGroup({ name: 'Bills' });
const cFood = await api.createCategory({ name: 'Food', group_id: gUsual });
const cFuel = await api.createCategory({ name: 'Fuel', group_id: gUsual });
const cPower = await api.createCategory({ name: 'Power', group_id: gBills });
const pCorner = await api.createPayee({ name: 'Corner Shop' });
const pKwik = await api.createPayee({ name: 'Kwik Mart' });
const pOld = await api.createPayee({ name: 'Old Bakery' });
const pNew = await api.createPayee({ name: 'New Bakery' });
await api.mergePayees(pNew, [pOld]);
const sRent = await send('schedule/create', { schedule: { name: 'Rent' }, conditions: [
  { op: 'is', field: 'payee', value: pCorner }, { op: 'isapprox', field: 'date', value: '2026-03-01' }, { op: 'is', field: 'amount', value: -90000 }] });
const sGym = await send('schedule/create', { schedule: { name: 'Gym' }, conditions: [
  { op: 'is', field: 'payee', value: pKwik }, { op: 'isapprox', field: 'date', value: '2026-03-10' }] });

const T = (o = {}) => ({ account: on, date: '2026-03-10', amount: -1250, payee: null, imported_payee: 'CORNER SHOP 12', category: null, ...o });
const hit = [{ op: 'append-notes', value: '[hit]' }];
const c = (op, field, value, options) => ({ op, field, value, ...(options ? { options } : {}) });
const one = (name, cond, txs, extra = {}) => ({ name, rules: [{ conditions: [cond], actions: hit, ...extra }], txs });
const split = (i, method, value, formula) => ({ op: 'set-split-amount', value, options: { splitIndex: i, method } });
const set = (field, value, splitIndex) => ({ op: 'set', field, value, ...(splitIndex ? { options: { splitIndex } } : {}) });

const cases = [
  // strings
  one('string is ignores case', c('is', 'imported_payee', 'Corner Shop 12'), [T(), T({ imported_payee: 'corner shop 13' }), T({ imported_payee: null })]),
  one('string is empty matches null, missing and empty', c('is', 'notes', ''), [T(), T({ notes: null }), T({ notes: '' }), T({ notes: 'x' })]),
  one('string isNot', c('isNot', 'imported_payee', 'kwik'), [T({ imported_payee: 'KWIK' }), T({ imported_payee: 'Kwik Mart' }), T({ imported_payee: 'Other' }), T({ imported_payee: null })]),
  one('string contains', c('contains', 'imported_payee', 'Shop'), [T(), T({ imported_payee: 'S hop' }), T({ imported_payee: null })]),
  one('string doesNotContain', c('doesNotContain', 'imported_payee', 'shop'), [T(), T({ imported_payee: 'Kwik' }), T({ imported_payee: null })]),
  one('string matches', c('matches', 'imported_payee', '^corner \\w+ \\d+$'), [T(), T({ imported_payee: 'the corner shop 12' }), T({ imported_payee: 'Corner Shop x' })]),
  one('string matches lower-cases the pattern, classes included', c('matches', 'imported_payee', 'SHOP\\D'), [T({ imported_payee: 'SHOP1' }), T({ imported_payee: 'SHOPX' })]),
  one('string matches invalid pattern', c('matches', 'imported_payee', 'fo**'), [T({ imported_payee: 'foo' })]),
  one('string matches alternation and anchors', c('matches', 'notes', '^(rent|gym)( fee)?$'), [T({ notes: 'Rent' }), T({ notes: 'gym fee' }), T({ notes: 'gym fees' }), T({ notes: null })]),
  one('string oneOf', c('oneOf', 'imported_payee', ['Corner Shop 12', 'Kwik', '']), [T(), T({ imported_payee: 'KWIK' }), T({ imported_payee: 'kwik 2' }), T({ imported_payee: null })]),
  one('string notOneOf', c('notOneOf', 'imported_payee', ['Corner Shop 12', 'Kwik']), [T(), T({ imported_payee: 'kwik 2' }), T({ imported_payee: 'Other' }), T({ imported_payee: null })]),
  one('notes hasTags needs all', c('hasTags', 'notes', '#food fun'), [T({ notes: 'lunch #food #fun' }), T({ notes: '#Food#FUN' }), T({ notes: '#food' }), T({ notes: '#foodie #fun' }), T({ notes: '##food #fun' }), T({ notes: null })]),
  one('notes hasAnyTag needs one', c('hasAnyTag', 'notes', '#food ##fun'), [T({ notes: 'a #fun\tb' }), T({ notes: '#funny' }), T({ notes: 'x ##food' }), T({ notes: null })]),
  one('notes hasTags without a tag matches all', c('hasTags', 'notes', '##'), [T({ notes: 'anything' }), T()]),
  one('notes hasAnyTag without a tag matches none', c('hasAnyTag', 'notes', '# #'), [T({ notes: '#x' })]),
  one('payee_name reads the payee', c('contains', 'payee_name', 'bak'), [T({ payee: pNew }), T({ payee: pCorner }), T(), T({ payee: 'no-such-payee' })]),
  // ids
  one('id is', c('is', 'payee', pCorner), [T({ payee: pCorner }), T({ payee: pKwik }), T()]),
  one('id is null needs the key', c('is', 'payee', null), [T(), (({ payee, ...t }) => t)(T()), T({ payee: pKwik })]),
  one('id isNot null', c('isNot', 'category', null), [T(), T({ category: cFood }), (({ category, ...t }) => t)(T())]),
  one('id isNot', c('isNot', 'payee', pCorner), [T({ payee: pCorner }), T({ payee: pKwik }), T()]),
  one('id oneOf', c('oneOf', 'category', [cFood, cFuel]), [T({ category: cFuel }), T({ category: cPower }), T()]),
  one('id notOneOf', c('notOneOf', 'category', [cFood, cFuel]), [T({ category: cFuel }), T({ category: cPower }), T()]),
  one('id contains tests the id text', c('contains', 'category', cFood.slice(2, 9).toUpperCase()), [T({ category: cFood }), T({ category: cFuel }), T()]),
  one('id contains lower case', c('contains', 'category', cFood.slice(2, 9)), [T({ category: cFood }), T({ category: cFuel }), T()]),
  one('id doesNotContain', c('doesNotContain', 'category', cFood.slice(2, 9)), [T({ category: cFood }), T({ category: cFuel }), T()]),
  one('id matches', c('matches', 'category', '^' + cFood.slice(0, 8) + '-'), [T({ category: cFood }), T({ category: cFuel }), T()]),
  one('id follows the payee mapping', c('is', 'payee', pOld), [T({ payee: pNew }), T({ payee: pOld }), T({ payee: pKwik })]),
  one('id oneOf follows the payee mapping', c('oneOf', 'payee', [pOld, pKwik]), [T({ payee: pNew }), T({ payee: pKwik }), T({ payee: pCorner })]),
  one('category_group reads the category', c('is', 'category_group', gUsual), [T({ category: cFood }), T({ category: cPower }), T(), T({ category: 'no-such-category' })]),
  one('account is', c('is', 'account', off), [T({ account: off }), T()]),
  one('account onBudget', c('onBudget', 'account', null), [T({ account: off }), T(), T({ account: 'no-such-account' })]),
  one('account offBudget', c('offBudget', 'account'), [T({ account: off }), T(), T({ account: 'no-such-account' })]),
  // dates
  one('date is day', c('is', 'date', '2026-03-10'), [T(), T({ date: '2026-03-11' })]),
  one('date is month', c('is', 'date', '2026-03'), [T(), T({ date: '2026-04-10' }), T({ date: '2025-03-10' })]),
  one('date is year', c('is', 'date', '2026'), [T(), T({ date: '2025-12-31' })]),
  one('date isapprox', c('isapprox', 'date', '2026-03-01'), ['2026-02-26', '2026-02-27', '2026-03-01', '2026-03-03', '2026-03-04'].map(date => T({ date }))),
  one('date gt', c('gt', 'date', '2026-03-10'), ['2026-03-09', '2026-03-10', '2026-03-11'].map(date => T({ date }))),
  one('date gte', c('gte', 'date', '2026-03-10'), ['2026-03-09', '2026-03-10', '2026-03-11'].map(date => T({ date }))),
  one('date lt', c('lt', 'date', '2026-03-10'), ['2026-03-09', '2026-03-10', '2026-03-11'].map(date => T({ date }))),
  one('date lte', c('lte', 'date', '2026-03-10'), ['2026-03-09', '2026-03-10', '2026-03-11'].map(date => T({ date }))),
  // numbers
  one('number is', c('is', 'amount', -1250), [T(), T({ amount: 1250 }), T({ amount: null }), (({ amount, ...t }) => t)(T())]),
  one('number is zero and null', c('is', 'amount', 0), [T({ amount: 0 }), T({ amount: null })]),
  one('number is with outflow', c('is', 'amount', 1250, { outflow: true }), [T(), T({ amount: 1250 })]),
  one('number is zero with outflow turns null into zero', c('is', 'amount', 0, { outflow: true }), [T({ amount: null }), T({ amount: 0 })]),
  one('number is with inflow', c('is', 'amount', 1250, { inflow: true }), [T(), T({ amount: 1250 })]),
  one('number isapprox', c('isapprox', 'amount', 1000), [924, 925, 1000, 1075, 1076, -1000].map(amount => T({ amount }))),
  one('number isapprox outflow', c('isapprox', 'amount', 1000, { outflow: true }), [-924, -925, -1075, -1076, 1000].map(amount => T({ amount }))),
  one('number isapprox rounds its threshold half up', c('isapprox', 'amount', 20), [17, 18, 22, 23].map(amount => T({ amount }))),
  one('number isapprox threshold of 100', c('isapprox', 'amount', -100), [-108, -107, -93, -92].map(amount => T({ amount }))),
  one('number isapprox threshold of 60', c('isapprox', 'amount', 60), [54, 55, 65, 66].map(amount => T({ amount }))),
  one('number isapprox zero reads null as zero', c('isapprox', 'amount', 0), [T({ amount: null }), T({ amount: 1 }), T({ amount: 0 })]),
  one('number isbetween either order', c('isbetween', 'amount', { num1: -1000, num2: -2000 }), [-999, -1000, -1500, -2000, -2001].map(amount => T({ amount }))),
  one('number isbetween reads null as zero', c('isbetween', 'amount', { num1: -5, num2: 5 }), [T({ amount: null }), T({ amount: 6 })]),
  one('number gt', c('gt', 'amount', -1250), [-1251, -1250, -1249].map(amount => T({ amount })).concat([T({ amount: null })])),
  one('number gte', c('gte', 'amount', -1250), [-1251, -1250, -1249].map(amount => T({ amount }))),
  one('number lt', c('lt', 'amount', -1250), [-1251, -1250, -1249].map(amount => T({ amount })).concat([T({ amount: null })])),
  one('number lte with a fraction', c('lte', 'amount', -1250.5), [-1251, -1250].map(amount => T({ amount }))),
  one('number gt with outflow compares the magnitude', c('gt', 'amount', 1000, { outflow: true }), [-1001, -1000, 2000].map(amount => T({ amount }))),
  one('number lt with inflow', c('lt', 'amount', 1000, { inflow: true }), [999, 1000, -5].map(amount => T({ amount }))),
  // booleans
  one('cleared is true', c('is', 'cleared', true), [T({ cleared: true }), T({ cleared: false }), T(), T({ cleared: null })]),
  one('reconciled is false', c('is', 'reconciled', false), [T({ reconciled: false }), T({ reconciled: true }), T()]),
  one('transfer is never filled', c('is', 'transfer', false), [T(), T({ transfer_id: 'x' })]),
  one('parent is never filled', c('is', 'parent', false), [T(), T({ is_parent: true })]),
  // combining
  { name: 'and needs every condition', rules: [{ conditions: [c('contains', 'imported_payee', 'shop'), c('lt', 'amount', 0)], actions: hit }], txs: [T(), T({ amount: 5 })] },
  { name: 'or needs one condition', rules: [{ op: 'or', conditions: [c('contains', 'imported_payee', 'kwik'), c('gt', 'amount', 0)], actions: hit }], txs: [T(), T({ amount: 5 }), T({ imported_payee: 'kwik' })] },
  { name: 'no conditions never matches', rules: [{ conditions: [], actions: hit }], txs: [T()] },
  { name: 'unknown conditions_op reads as and', rules: [{ op: 'xor', conditions: [c('contains', 'imported_payee', 'shop'), c('gt', 'amount', 0)], actions: hit }], txs: [T(), T({ amount: 5 })] },
  // the two indexes decide which rules are tried at all
  { name: 'index: or-rule keyed by payee and imported payee is not tried', rules: [{ op: 'or', conditions: [c('is', 'imported_payee', 'kwik'), c('is', 'payee', pKwik), c('lt', 'amount', 0)], actions: hit }], txs: [T(), T({ imported_payee: 'kite' }), T({ payee: pKwik })] },
  { name: 'index: isNot on both keys is not tried', rules: [{ conditions: [c('isNot', 'imported_payee', 'kwik'), c('isNot', 'payee', pKwik)], actions: hit }], txs: [T(), T({ imported_payee: 'kite' }), T({ payee: pKwik }), T({ imported_payee: null })] },
  { name: 'index: only the first condition on a field keys the rule', rules: [{ op: 'or', conditions: [c('is', 'imported_payee', 'kwik'), c('is', 'imported_payee', 'corner shop 12'), c('is', 'payee', pKwik)], actions: hit }], txs: [T(), T({ imported_payee: 'karaoke' })] },
  { name: 'index: an empty oneOf keys nothing', rules: [{ op: 'or', conditions: [c('oneOf', 'imported_payee', []), c('oneOf', 'payee', []), c('lt', 'amount', 0)], actions: hit }], txs: [T()] },
  // actions
  { name: 'set fields', rules: [{ conditions: [c('contains', 'imported_payee', 'shop')], actions: [set('notes', 'n'), set('category', cFood), set('payee', pKwik), set('cleared', true), set('date', '2026-04-01'), set('amount', -99), set('imported_payee', 'Shop'), set('account', off)] }], txs: [T(), T({ notes: 'old', cleared: false })] },
  { name: 'set to null and set payee through the mapping', rules: [{ conditions: [c('contains', 'imported_payee', 'shop')], actions: [set('category', null), set('notes', null), set('payee', pOld)] }], txs: [T({ category: cFood, notes: 'x' })] },
  { name: 'set payee_name to a known payee', rules: [{ conditions: [c('contains', 'imported_payee', 'shop')], actions: [set('payee_name', 'kwik mart')] }], txs: [T(), T({ payee: pCorner })] },
  { name: 'set payee_name to a new payee creates it once', rules: [{ conditions: [c('contains', 'imported_payee', 'shop')], actions: [set('payee_name', 'Brand New Place')] }], txs: [T(), T()] },
  { name: 'set payee_name empty clears the payee', rules: [{ conditions: [c('contains', 'imported_payee', 'shop')], actions: [set('payee_name', '')] }], txs: [T({ payee: pCorner })] },
  { name: 'set category_group and transfer do not survive', rules: [{ conditions: [c('contains', 'imported_payee', 'shop')], actions: [set('category_group', gBills), set('transfer', true), set('reconciled', true)] }], txs: [T()] },
  { name: 'prepend and append notes', rules: [{ conditions: [c('contains', 'imported_payee', 'shop')], actions: [{ op: 'prepend-notes', value: 'A ' }, { op: 'append-notes', value: ' Z' }] }], txs: [T({ notes: 'mid' }), T(), T({ notes: '' }), T({ notes: null })] },
  { name: 'link-schedule and delete-transaction', rules: [{ conditions: [c('contains', 'imported_payee', 'shop')], actions: [{ op: 'link-schedule', value: 'some-schedule' }, { op: 'delete-transaction' }] }], txs: [T()] },
  // chains, stages, rank
  { name: 'stages run pre, default, post and then by score and id', rules: [
    { id: 'z-post', stage: 'post', conditions: [c('contains', 'imported_payee', 'shop')], actions: [{ op: 'append-notes', value: '6' }] },
    { id: 'y-is', stage: null, conditions: [c('is', 'imported_payee', 'corner shop 12')], actions: [{ op: 'append-notes', value: '5' }] },
    { id: 'x-oneof-gt', stage: null, conditions: [c('oneOf', 'imported_payee', ['corner shop 12']), c('lt', 'amount', 0)], actions: [{ op: 'append-notes', value: '4' }] },
    { id: 'b-contains', stage: null, conditions: [c('contains', 'imported_payee', 'shop')], actions: [{ op: 'append-notes', value: '3' }] },
    { id: 'a-contains', stage: null, conditions: [c('contains', 'imported_payee', 'corner')], actions: [{ op: 'append-notes', value: '2' }] },
    { id: 'zz-pre', stage: 'pre', conditions: [c('is', 'imported_payee', 'corner shop 12'), c('is', 'amount', -1250)], actions: [{ op: 'append-notes', value: '1' }] },
  ], txs: [T()] },
  { name: 'a later rule sees what an earlier one set', rules: [
    { id: 'a', stage: 'pre', conditions: [c('contains', 'imported_payee', 'shop')], actions: [set('payee_name', 'Kwik Mart')] },
    { id: 'b', stage: null, conditions: [c('is', 'payee', pKwik)], actions: [set('category', cPower)] },
    { id: 'c', stage: 'post', conditions: [c('is', 'category_group', gBills)], actions: hit },
    { id: 'd', stage: 'post', conditions: [c('is', 'payee_name', 'kwik mart')], actions: [{ op: 'append-notes', value: '[name]' }] },
  ], txs: [T()] },
  { name: 'category_group follows a cleared category', rules: [
    { id: 'a', stage: 'pre', conditions: [c('contains', 'imported_payee', 'shop')], actions: [set('category', null)] },
    { id: 'b', stage: null, conditions: [c('is', 'category_group', gUsual)], actions: hit },
  ], txs: [T({ category: cFood })] },
  // schedules
  { name: 'schedule: its own rule runs unmatched, other schedules are skipped', rules: [{ id: 'plain', conditions: [c('lt', 'amount', 0)], actions: hit }],
    txs: [T({ schedule: sRent, payee: pKwik }), T({ payee: pKwik }), T({ schedule: 'no-such-schedule', payee: pKwik }), T({ payee: pCorner, date: '2026-03-02', amount: -90000 })] },
  // splits
  { name: 'split fixed amounts', rules: [{ conditions: [c('contains', 'imported_payee', 'shop')], actions: [split(1, 'fixed-amount', -1000), split(2, 'fixed-amount', -250), set('category', cFood, 1), set('category', cFuel, 2), set('notes', 'second', 2)] }], txs: [T({ payee: pCorner, cleared: true }), T({ id: 'tx-1', sort_order: 5000, amount: -2000 })] },
  { name: 'split percent and remainder', rules: [{ conditions: [c('contains', 'imported_payee', 'shop')], actions: [split(1, 'fixed-amount', -100), split(2, 'fixed-percent', 50), split(3, 'remainder'), split(4, 'remainder')] }], txs: [T(), T({ amount: -2397 }), T({ amount: 50 }), T({ amount: 0 })] },
  { name: 'split percent rounds half up', rules: [{ conditions: [c('contains', 'imported_payee', 'shop')], actions: [split(1, 'fixed-percent', 50), split(2, 'fixed-percent', 33.3)] }], txs: [T({ amount: -5 }), T({ amount: 5 }), T({ amount: 1001 }), T({ amount: -1001 })] },
  { name: 'split remainders share and the last takes the rounding', rules: [{ conditions: [c('contains', 'imported_payee', 'shop')], actions: [split(1, 'remainder'), split(2, 'remainder'), split(3, 'remainder')] }], txs: [T({ amount: -1000 }), T({ amount: 1001 }), T({ amount: -5 })] },
  { name: 'split with parent actions and a payee per split', rules: [{ conditions: [c('contains', 'imported_payee', 'shop')], actions: [set('notes', 'parent'), split(1, 'remainder'), set('payee', pKwik, 2), split(2, 'fixed-amount', -1)] }], txs: [T({ payee: pCorner })] },
  { name: 'split index out of order crashes upstream', rules: [{ conditions: [c('contains', 'imported_payee', 'shop')], actions: [split(2, 'remainder'), split(1, 'remainder')] }], txs: [T()] },
  { name: 'split is not applied to a child', rules: [{ conditions: [c('contains', 'imported_payee', 'shop')], actions: [set('notes', 'n'), split(1, 'remainder')] }], txs: [T({ is_child: true, parent_id: 'p' })] },
  { name: 'split on a transaction that is already split', rules: [{ conditions: [c('contains', 'imported_payee', 'shop')], actions: [split(1, 'fixed-amount', -7), split(2, 'remainder')] }],
    txs: [T({ id: 'par', is_parent: true, subtransactions: [{ id: 'k1', amount: -1000, is_child: true, parent_id: 'par', sort_order: -1 }, { id: 'k2', amount: -250, is_child: true, parent_id: 'par', sort_order: -2 }] })] },
  { name: 'two split rules in a row', rules: [
    { id: 'a', conditions: [c('contains', 'imported_payee', 'shop')], actions: [split(1, 'fixed-amount', -1000), split(2, 'remainder')] },
    { id: 'b', conditions: [c('contains', 'imported_payee', 'corner')], actions: [split(1, 'fixed-amount', -3), set('notes', 'again', 1)] },
  ], txs: [T()] },
  { name: 'split set payee_name on a split keeps the marker', rules: [{ conditions: [c('contains', 'imported_payee', 'shop')], actions: [split(1, 'remainder'), set('payee_name', 'Split Place', 1)] }], txs: [T()] },
  // rules upstream refuses stay inert and do not stop the others
  { name: 'refused rules are inert', raw: true, rules: [
    { id: 'ok', conditions: stored([c('contains', 'imported_payee', 'shop')]), actions: stored(hit) },
    { id: 'bad-op', conditions: stored([c('soundsLike', 'imported_payee', 'shop')]), actions: stored([set('notes', 'no')]) },
    { id: 'bad-action', conditions: stored([c('contains', 'imported_payee', 'shop')]), actions: stored([{ op: 'set-tag', value: 'x' }, set('notes', 'no')]) },
    { id: 'bad-field', conditions: stored([c('is', 'saved', 'x')]), actions: stored([set('notes', 'no')]) },
    { id: 'bad-date', conditions: stored([c('is', 'date', '2026-13-01'), c('contains', 'imported_payee', 'shop')]), actions: stored([set('notes', 'no')]) },
    { id: 'bad-notes-oneof', conditions: stored([c('oneOf', 'notes', ['a'])]), actions: stored([set('notes', 'no')]) },
    { id: 'bad-null-string', conditions: stored([c('is', 'imported_payee', null)]), actions: stored([set('notes', 'no')]) },
    { id: 'bad-empty-contains', conditions: stored([c('contains', 'notes', '')]), actions: stored([set('notes', 'no')]) },
    { id: 'bad-between', conditions: stored([c('is', 'amount', { num1: 1, num2: 2 })]), actions: stored([set('notes', 'no')]) },
    { id: 'bad-bool', conditions: stored([c('is', 'cleared', 'true')]), actions: stored([set('notes', 'no')]) },
    { id: 'bad-gt-month', conditions: stored([c('gt', 'date', '2026-03')]), actions: stored([set('notes', 'no')]) },
    { id: 'bad-account', conditions: stored([c('contains', 'imported_payee', 'shop')]), actions: stored([set('account', '')]) },
    { id: 'bad-set-field', conditions: stored([c('contains', 'imported_payee', 'shop')]), actions: stored([set('nope', 'x')]) },
    { id: 'bad-item', conditions: '[5]', actions: stored([set('notes', 'no')]) },
    { id: 'bad-recur', conditions: stored([c('is', 'date', { start: '2026-01-01', frequency: 'hourly' })]), actions: stored([set('notes', 'no')]) },
    { id: 'public-names', conditions: JSON.stringify([c('contains', 'imported_payee', 'shop'), { op: 'is', field: 'payee', value: null, type: 'id', customName: 'kept' }]), actions: JSON.stringify([{ op: 'append-notes', value: '[public]', type: 'id', field: 'notes' }]) },
  ], txs: [T()] },
];

const recur = [
  ['monthly on the start day', { start: '2026-01-31', frequency: 'monthly' }],
  ['monthly every 3', { start: '2025-11-12', frequency: 'monthly', interval: 3 }],
  ['monthly day patterns', { start: '2026-01-10', frequency: 'monthly', patterns: [{ type: 'day', value: 15 }, { type: 'day', value: -1 }, { type: 'day', value: 31 }] }],
  ['monthly weekday patterns', { start: '2026-01-10', frequency: 'monthly', patterns: [{ type: 'MO', value: 2 }, { type: 'FR', value: -1 }, { type: 'SU', value: 5 }] }],
  ['monthly mixed patterns every 2', { start: '2026-01-10', frequency: 'monthly', interval: 2, patterns: [{ type: 'day', value: 1 }, { type: 'TU', value: 1 }] }],
  ['monthly mixed patterns with a count', { start: '2026-01-10', frequency: 'monthly', endMode: 'after_n_occurrences', endOccurrences: 3, patterns: [{ type: 'day', value: 20 }, { type: 'WE', value: 1 }] }],
  ['weekly every 2', { start: '2026-01-07', frequency: 'weekly', interval: 2 }],
  ['weekly with an end date', { start: '2026-01-07', frequency: 'weekly', endMode: 'on_date', endDate: '2026-02-04' }],
  ['daily every 3 with a count', { start: '2026-01-05', frequency: 'daily', interval: 3, endMode: 'after_n_occurrences', endOccurrences: 4 }],
  ['yearly leap day', { start: '2024-02-29', frequency: 'yearly' }],
  ['yearly every 2', { start: '2024-03-15', frequency: 'yearly', interval: 2 }],
  ['monthly 31st with a count', { start: '2026-01-31', frequency: 'monthly', endMode: 'after_n_occurrences', endOccurrences: 3 }],
  ['monthly skipWeekend is not applied to matching', { start: '2026-01-03', frequency: 'monthly', skipWeekend: true, weekendSolveMode: 'after' }],
  ['monthly interval zero and endMode never', { start: '2026-01-05', frequency: 'monthly', interval: 0, endMode: 'never', endOccurrences: 1 }],
];

const known = new Set();
const live = async () => (await db.all('SELECT id, stage, conditions_op, conditions, actions FROM rules WHERE tombstone = 0 ORDER BY id'));
const payeeRows = async () => db.all('SELECT id, name, tombstone FROM payees ORDER BY id');
const world = {
  accounts: Object.fromEntries((await db.all('SELECT id, offbudget FROM accounts')).map(a => [a.id, a.offbudget === 1])),
  categories: Object.fromEntries((await db.all('SELECT id, cat_group FROM categories')).map(r => [r.id, r.cat_group])),
  payees: await payeeRows(),
  mappings: Object.fromEntries((await db.all('SELECT id, targetId FROM payee_mapping UNION ALL SELECT id, transferId FROM category_mapping')).filter(r => r.id !== r.targetId).map(r => [r.id, r.targetId])),
  schedules: Object.fromEntries((await db.all('SELECT id, rule FROM schedules')).map(s => [s.id, s.rule])),
};
const base = await live();
for (const group of [world.accounts, world.categories, world.schedules]) Object.keys(group).forEach(k => known.add(k));
world.payees.forEach(p => known.add(p.id)); base.forEach(r => known.add(r.id));
[gUsual, gBills].forEach(g => known.add(g));
const ph = placeholders(known);

async function withRules(tag, rules, raw, body) {
  const ids = [];
  for (const [i, r] of rules.entries()) {
    const id = `rule-${String(tag).padStart(3, "0")}-${r.id ?? i}`;
    ids.push(id);
    await db.insert('rules', { id, stage: r.stage ?? null, conditions_op: r.op ?? 'and',
      conditions: raw ? r.conditions : stored(r.conditions), actions: raw ? r.actions : stored(r.actions) });
  }
  const rows = (await live()).filter(r => ids.includes(r.id));
  try { return await body(rows); } finally { for (const id of ids) await db.delete_('rules', id); }
}

const run = [];
for (const [n, cs] of cases.entries()) {
  await withRules(n, cs.rules, cs.raw, async rows => {
    const txs = [];
    for (const tx of cs.txs) {
      const before = (await payeeRows()).length;
      let expected, error;
      try { expected = shape(await send('rules-run', { transaction: tx })); } catch (e) { error = String(e.message ?? e); }
      const created = (await payeeRows()).slice(0).filter(p => !known.has(p.id)).map(p => p.name);
      const after = (await payeeRows()).length;
      txs.push({ transaction: tx, ...(error ? { error } : { expected }), created_payees: after - before });
    }
    run.push({ name: cs.name, rules: rows, transactions: txs });
  });
}

const day = (s, n) => { const d = new Date(s + 'T12:00:00Z'); d.setUTCDate(d.getUTCDate() + n); return d.toISOString().slice(0, 10); };
const recurOut = [];
for (const [n, [name, config]] of recur.entries()) {
  for (const op of ['is', 'isapprox']) {
    const from = '2025-12-20', days = name.startsWith('yearly') ? 0 : 200;
    const dates = days ? Array.from({ length: days }, (_, i) => day(from, i))
      : [2023, 2024, 2025, 2026, 2027, 2028, 2029, 2030, 2032].flatMap(y => ['02-26', '02-27', '02-28', '02-29', '03-01', '03-02', '03-03', '03-13', '03-15', '03-17', '03-18'].map(md => `${y}-${md}`)).filter(d => !isNaN(new Date(d + 'T00:00:00Z')) && new Date(d + 'T00:00:00Z').toISOString().slice(0, 10) === d);
    await withRules(`recur-${n}-${op}`, [{ conditions: [c(op, 'date', config)], actions: hit }], false, async () => {
      let bits = '';
      for (const date of dates) bits += (await send('rules-run', { transaction: T({ date }) })).notes === '[hit]' ? '1' : '0';
      recurOut.push({ name, op, config, dates: days ? { from, days } : { list: dates }, matches: bits });
    });
  }
}

const out = ph({ world, base_rules: base, run, recur: recurOut });
fs.writeFileSync(outFile, JSON.stringify(out, null, 1));
log(`run cases ${run.length}, transactions ${run.reduce((a, r) => a + r.transactions.length, 0)}, recur ${recurOut.length}`);
await api.shutdown();
