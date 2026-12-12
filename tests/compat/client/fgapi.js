// fgbudget's own JSON API, /api/v1, as the web UI calls it: bodies ride in { data },
// the key is a bearer token, and a scoped endpoint names its budget with ?budget=.
'use strict';

const { check } = require('./check');

function fgApi(serverURL, token, budgetId) {
  async function call(method, route, { query = {}, body, expect = 200 } = {}) {
    const url = new URL(`${serverURL}/api/v1${route}`);
    if (budgetId) url.searchParams.set('budget', budgetId);
    for (const [key, value] of Object.entries(query)) url.searchParams.set(key, value);
    const reply = await fetch(url, {
      method,
      headers: { authorization: `Bearer ${token}`, 'content-type': 'application/json' },
      body: body === undefined ? undefined : JSON.stringify({ data: body }),
    });
    const text = await reply.text();
    check(reply.status === expect, `${method} ${url.pathname}${url.search} answered ${reply.status}, expected ${expect}: ${text}`);
    return JSON.parse(text).data;
  }

  return {
    budgetId,
    get: (route, query) => call('GET', route, { query }),
    // A POST that makes something answers 201.
    create: (route, body) => call('POST', route, { body, expect: 201 }),
    post: (route, body) => call('POST', route, { body }),
    put: (route, body) => call('PUT', route, { body }),
    patch: (route, body) => call('PATCH', route, { body }),
    remove: route => call('DELETE', route),

    // Every page of the list: the cursor of one page is the `after` of the next.
    async transactions() {
      const all = [];
      let after = null;
      do {
        const page = await call('GET', '/transactions', { query: after ? { size: 500, after } : { size: 500 } });
        all.push(...page.items);
        after = page.next;
      } while (after);
      return all;
    },
  };
}

// The sync routes list the same file under the same id, with the group a client downloads by.
async function syncGroupOf(serverURL, token, fileId) {
  const reply = await fetch(`${serverURL}/sync/list-user-files`, { headers: { 'x-actual-token': token } });
  check(reply.ok, `list-user-files answered ${reply.status}`);
  const file = (await reply.json()).data.find(f => f.fileId === fileId && !f.deleted);
  check(file && file.groupId, `list-user-files does not list budget ${fileId} with a groupId`);
  return file.groupId;
}

module.exports = { fgApi, syncGroupOf };
