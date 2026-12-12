# fgbudget-categorizer

Asks a small local language model for the category of a transaction, through an OpenAI-compatible
`/v1/chat/completions` endpoint (llama-swap, LiteLLM). Plain structs in and out; no database.

- `Categorizer::new(http, settings)`: takes a `reqwest::Client`, so trust roots are the caller's.
- `categorize(&categories, &examples, &transaction)`: a `Suggestion` with a `Choice`
  (`Category(id)`, `None`, `Unrecognized`), a confidence from 0 to 100 and a one-line reason.
- `categorize_batch`: one answer per transaction, in order, `concurrency` requests at a time.
  Up to `batch_size` transactions within `batch_max_chars` of their data share one request,
  labeled `t1`, `t2`, ... by position. Its reply is checked item by item: a label it was not
  asked about is ignored, one named twice keeps its first answer, and one left out or given a
  confidence outside 0 to 100 is asked again alone. A reply that is not the JSON asked for
  sends the whole run one by one; a status or a timeout fails the run without asking again.
  `batch_size = 1` (the library default) sends exactly the single question.
- `split_receipt(&categories, &lines)`: the same lines back, each with an optional category.
  Text and amounts are copied from the input; a reply that carries anything else is refused.
- `complete(&http, &settings, ChatRequest)`: one question with the caller's own fixed instructions
  and JSON schema, over the same transport; `clean` is the text cleaning the prompts use.
  `fgbudget-receipts` extracts receipts through both.
- `exchange(&http, &settings, &body)`: a body the caller built whole, such as a conversation
  with tools, sent over the same transport; the answer's bytes come back unread.

The model only labels. The request fixes the answer to a JSON schema whose `category` is an enum
of the caller's category ids plus `none`, at temperature 0, and the reply is checked against the
same list again: an id outside it is `Unrecognized`, never a category. Arithmetic never comes
from the model.

Transaction text is untrusted (banks, email, receipts). `prompt.rs` holds every word a category
question sends: fixed
instructions, then the data as JSON, one object per line, after control and invisible characters
are removed and lengths cut. No value can end its line or add to the enum.

Only a transport error is retried as it was sent: the wait starts at `retry_backoff`, doubles
each time up to eight seconds, and is spread over its upper half. A status, a timeout or a malformed reply is
returned as it is, and no error carries the prompt, the reply or the key. A reply wrapped whole
in one Markdown code fence is read as its inside (`json_text`); any other text around the JSON
makes the reply malformed. The caller decides whether to ask again (`reply_retries` in the
inbox).

## Tokens and reasoning models

`max_tokens` is the room for the answer itself: a category choice is about 50 tokens, and a
receipt adds 32 a line. A model that reasons first spends that room before it answers, so by
default (`thinking` off) each request carries `chat_template_kwargs: {"enable_thinking": false}`.
With `thinking` on the switch is left out and `reasoning_tokens` is added to every budget,
`complete`'s included. An answer is only ever read from `content`, never from
`reasoning_content`.

A reply cut at the token limit before its JSON is whole is `TruncatedReply`, not malformed. It
is asked for again at most twice, each time with thinking off and twice the tokens (up to
8192), so no request repeats one that was cut; then the error is returned. Each unusable reply
is logged at debug with its reason class, finish reason, completion tokens and a masked outline
(`reply_shape`), never its text; whoever asked counts them and warns once.

The confidence is the model's number as written, 0 to 100. The prompt spells the scale out;
a reply of 1 is one percent and is never scaled up.

## Settings for the wiring step

| Variable | Default | Field |
|---|---|---|
| `FGBUDGET_CATEGORIZER_ENABLED` | `false` | whether `fgbudget-worker` builds a `Categorizer` at all |
| `FGBUDGET_CATEGORIZER_BASE_URL` | none, required when enabled | `Endpoint::parse`; https, or http to loopback |
| `FGBUDGET_CATEGORIZER_MODEL` | none, required when enabled | `Settings::model` |
| `FGBUDGET_CATEGORIZER_API_KEY_FILE` | unset | `ApiKey::parse` of the file's content |
| `FGBUDGET_CATEGORIZER_REQUEST_TIMEOUT_SECS` | `120` | `Settings::request_timeout` |
| `FGBUDGET_CATEGORIZER_MAX_TOKENS` | `96` | `Settings::max_tokens`, 16 to 1024 |
| `FGBUDGET_CATEGORIZER_THINKING` | `false` | `Settings::thinking` |
| `FGBUDGET_CATEGORIZER_REASONING_TOKENS` | `1024` | `Settings::reasoning_tokens`, 64 to 8192 |
| `FGBUDGET_CATEGORIZER_MAX_RETRIES` | `2` | `Settings::max_retries`, at most 5 |
| `FGBUDGET_CATEGORIZER_CONCURRENCY` | `2` | `Settings::concurrency`, 1 to 16 |
| `FGBUDGET_CATEGORIZER_BATCH_SIZE` | `8` | `Settings::batch_size`, 1 to 50 |
| `FGBUDGET_CATEGORIZER_BATCH_MAX_CHARS` | `6000` | `Settings::batch_max_chars`, 500 to 100000 |
| `FGBUDGET_CATEGORIZER_CONNECT_TIMEOUT_SECS` | `10` | the client's connect timeout, 1 to 120 |
| `FGBUDGET_CATEGORIZER_CA_FILE` | unset | trust roots of the `reqwest::Client` |
