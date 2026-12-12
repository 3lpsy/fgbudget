// What a failed comparison is, apart from an error: main() names the two differently.
'use strict';

class Mismatch extends Error {}

function check(condition, message) {
  if (!condition) throw new Mismatch(message);
}

// Collects every disagreement of one step, so a run reports all of them and not only the first.
class Differences {
  constructor() {
    this.lines = [];
  }

  // One field, as fgbudget's own API and as the upstream client report it.
  same(what, apiSays, clientSays) {
    if (JSON.stringify(apiSays) !== JSON.stringify(clientSays)) {
      this.lines.push(
        `${what}: /api/v1 says ${JSON.stringify(apiSays)}, the upstream client says ${JSON.stringify(clientSays)}`,
      );
    }
  }

  add(line) {
    this.lines.push(line);
  }

  // Two maps keyed by id must name the same ids; answers the ids both hold.
  sameIds(kind, fromApi, fromClient, label) {
    for (const id of Object.keys(fromApi)) {
      if (!(id in fromClient)) this.add(`${kind} ${label(fromApi[id])}: listed by /api/v1, unknown to the upstream client`);
    }
    for (const id of Object.keys(fromClient)) {
      if (!(id in fromApi)) this.add(`${kind} ${label(fromClient[id])}: read by the upstream client, not listed by /api/v1`);
    }
    return Object.keys(fromApi).filter(id => id in fromClient);
  }

  finish() {
    check(this.lines.length === 0, `${this.lines.length} disagreement(s)\n  ${this.lines.join('\n  ')}`);
  }
}

module.exports = { Mismatch, check, Differences };
