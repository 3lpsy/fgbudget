// Wall time under the generator's control. The client reads `new Date()` and `Date.now()` for
// today's date, a transaction's sort_order and its message timestamps; pinning them makes the
// vectors the same bytes on every run. Load this before the client.
'use strict';

process.env.TZ = 'UTC';

const RealDate = Date;
// 2026-03-15T12:00:00Z, a Sunday in the middle of a month and far from a day boundary.
const BASE = RealDate.UTC(2026, 2, 15, 12, 0, 0);
const STEP_MS = 1000;
let now = BASE;

class PinnedDate extends RealDate {
  constructor(...args) {
    if (args.length === 0) super(now);
    else super(...args);
  }
  static now() {
    return now;
  }
}
global.Date = PinnedDate;

// Each step of a scenario runs one second after the one before it.
function setStep(index) {
  now = BASE + index * STEP_MS;
  return now;
}

module.exports = { BASE, STEP_MS, TODAY: '2026-03-15', setStep };
