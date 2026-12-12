# fgbudget-receipts

Reads forwarded mail as untrusted input for received mail (`fgbudget-mail-intake`). An inbound
mail service (Amazon SES) writes each raw message to a bucket; the worker lists them, has this
crate parse and judge each one, and ranks the bank transactions it could belong to. Plain
structs in and out; no database.

- `store`: `Store::new(http, config, credentials, limits)`, then `list` (paginated, bounded),
  `get` (size-capped) and `finish(key, Outcome)`, which moves the object to the processed or
  rejected prefix, or deletes it when none is set, so each message is listed once. A small
  SigV4 signer: virtual-hosted on AWS, path-style under `endpoint`. Only keys under the prefix
  are touched; https only, or http to a loopback address. Bucket names with dots are refused.
- `message`: `head(raw, &limits)` reads only the headers above the first blank line (size and
  that block bounded first): From, Return-Path and the verdicts. `admit(&head, &policy)`
  accepts a message only when From and Return-Path are allowlisted and every recorded verdict
  is a pass; by default the spam, virus and DMARC verdicts must be present. SPF, DKIM and
  DMARC come only from the topmost Authentication-Results of the receiving server, and a scan
  stated twice with different results fails. Callers admit before `parse(raw, &limits)`, which
  bounds parts and nesting, then reads the forwarded sender and date, the best text
  (text/plain, else HTML with tags, scripts and styles removed) and the attachments (PDF and
  image bytes kept, never opened). Nothing is fetched, rendered or run.
- `extract`: `parse_minor` turns a decimal string into integer minor units with no float,
  `minor_digits` gives a currency's precision, and `prepass` finds labelled totals and dates
  by pattern. `Receipt` is what `matching` weighs.
- `matching`: `rank(&receipt, &candidates, &settings)` orders bank transactions: exact amount
  inside the date window, then within the tip tolerance, payee similarity as tie-break (the
  payee name or the bank's text, whichever is closer; under 30 of 100 counts as none), then
  the nearer date. Each entry carries its reasons. It decides nothing. `clearly_best` names
  the one a caller may act on: the only one, the only exact amount, a payee 30 points closer,
  or, where no payee resembles the merchant and the amounts are exact, a date within 2 days
  of the purchase with the runner-up at least 4 days further.

The secret key is read from a file and never prints; no error carries a URL, a header or the
email. Build the HTTP client with `redirect(Policy::none())`.

## Settings

`fgbudget-config` reads the `[mail]` table (`FGBUDGET_MAIL_*`) and `fgbudget-worker` builds
`StoreConfig`, `Credentials`, `StoreLimits` and `SenderPolicy` from it; `fgbudget-mail-intake`
holds `MessageLimits` and `MatchSettings`. `config.example.toml` lists every key with its
default and range.
