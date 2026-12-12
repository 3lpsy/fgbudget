# fgbudget-mail-read

Reads what a received message is about: merchant, amount, date, order number and lines.
Two readers, each marking what it found (`Source`), and every value checked in Rust.
`docs/internal/RECEIVED_MAIL.md` has the design.

- `patterns(input)`: deterministic. The total from `fgbudget-receipts`' pre-pass (only when
  every total line agrees), else an "amount charged" or "you paid" line; the first date
  within 60 days before and one after the message arrived, else the day it arrived; an order
  number after the word "order"; the merchant from the sender's name, else its domain.
- `ModelReader::read(input)`: a small local model at temperature 0 with a schema in which
  every field may be null. Amounts come back as decimal strings parsed by digits; dates
  outside the same window, text past its cap and lines past 30 are dropped, never repaired.
  A reply that fails the schema is asked for again `reply_retries` times.
  With reference context enabled, matching passages follow the email as separate JSON records.
- `ReadError::is_outage()`: the model could not be reached or did not answer in time, as
  opposed to answering badly. `ModelReader::is_answering(day)` asks about an invented
  receipt, so the caller can tell a model that is down from a message it cannot read.
- `Reading::fill(other)`: takes what `other` found where this reading found nothing.

The message is untrusted: the model is sent fixed instructions and the text below them as
JSON lines, cleaned and capped at `max_input_chars`. Nothing read is logged.
