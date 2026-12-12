# fgbudget-hlc

Hybrid logical clock timestamps as upstream formats and orders them. No I/O and no global clock:
wall time is an argument and the caller stores the result. Depends on `thiserror` only.

- `Timestamp`: milliseconds since the epoch, a 16-bit counter and a `NodeId`. `Display` prints
  upstream's 46 characters, `2024-03-05T14:22:07.123Z-002A-8b2c4d6e0f1a3b5c`: ISO time in UTC,
  the counter as four upper-case hex digits, the node. `Ord` equals the ordering of those
  strings, so sorting timestamps and sorting the text column agree.
- `NodeId`: one to sixteen hex digits, left-padded with `0`, case kept. `NodeId::ZERO` is the
  node of `Timestamp::ZERO` and of the `since` a client builds from a trie diff.
- `clock.send(now)`: the timestamp for a new local message. `clock.recv(&message, now)`: the
  clock after merging a remote timestamp. Both return the new clock and leave the old one to the
  caller, so a refused call changes nothing.
- `ClockError`: `SendDrift` and `RecvDrift` (more than `MAX_DRIFT_MS` ahead of wall time;
  `is_drift()` covers both), `Overflow` (counter past `MAX_COUNTER`), with upstream's messages.
  `WallRange` is fgbudget's own: wall time past year 9999 has no 46-character form.

## Parsing is strict

`str::parse::<Timestamp>()` accepts exactly the string `Display` prints and nothing else.
Upstream's parser goes through `Date.parse` and `parseInt`, so it also takes a short or
lower-case counter, a short or empty node and other date spellings, and prints them back in the
canonical form. Clients only produce the canonical form, and a strict parser keeps one string per
timestamp: the string in the message log is the string that was hashed into the trie. The three
lenient inputs in `tests/vectors/timestamp.json` are asserted to be refused. A node id is also
limited to hex digits, where upstream takes any text without a `-`.

A message whose timestamp does not parse is an error for the whole sync request, as it is
upstream for a timestamp upstream cannot parse.

## Not here

The stored clock (`{"timestamp", "merkle"}`), the timestamp's hash (`fgbudget-merkle`) and making
a node id, which needs randomness: upstream takes the last 16 hex digits of a UUID v4.
