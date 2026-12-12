// Stand-in for #server/db: the same thin calls into upstream's own sqlite backend. insert,
// update and delete_ follow db/index.ts line for line: one message per field, each with send().
import * as sqlite from '#platform/server/sqlite';
import { Timestamp } from '@actual-app/crdt';
import { sendMessages } from '#server/sync';

let db = null;
let cached = new Map();
export function setDatabase(d) { db = d; cached = new Map(); }
export function getDatabase() { return db; }
export function runQuery(sql, params, fetchAll) { return sqlite.runQuery(db, sql, params, fetchAll); }
export function execQuery(sql) { sqlite.execQuery(db, sql); }
export function cache(sql) {
  let s = cached.get(sql);
  if (!s) { s = sqlite.prepare(db, sql); cached.set(sql, s); }
  return s;
}
export function transaction(fn, options) { return sqlite.transaction(db, fn, options); }
export async function all(sql, params) { return runQuery(sql, params, true); }
export async function update(table, params) {
  const fields = Object.keys(params).filter(k => k !== 'id');
  await sendMessages(fields.map(k => ({ dataset: table, row: params.id, column: k, value: params[k], timestamp: Timestamp.send() })));
}
export async function insert(table, row) {
  const fields = Object.keys(row).filter(k => k !== 'id');
  await sendMessages(fields.map(k => ({ dataset: table, row: row.id, column: k, value: row[k], timestamp: Timestamp.send() })));
}
export async function delete_(table, id) {
  await sendMessages([{ dataset: table, row: id, column: 'tombstone', value: 1, timestamp: Timestamp.send() }]);
}
