# fgbudget-sync-values

The tagged strings a sync message carries in `Message.value`.

| Value | Encoded |
|---|---|
| `Value::Null` | `0:` |
| `Value::Number(n)` | `N:` and JavaScript's `String(n)`: `N:-4599`, `N:12.5`, `N:1e+21` |
| `Value::String(s)` | `S:` and the text, verbatim |
| `Value::Unknown(raw)` | `raw`, unchanged |

- `serialize(&value)`: the string to send.
- `deserialize(encoded)`: upstream's `deserializeValue`. A tag other than `0:`, `N:` or `S:` is
  `ValueError::InvalidTypeKey`, whose message is upstream's and repeats the value.
- `deserialize_safe(encoded)`: upstream's `deserializeValueSafe`, for inbound messages. An
  unknown tag becomes `Value::Unknown`, to be logged and deferred as it came.

## Numbers

Reading follows `parseFloat`: leading white space is skipped, the longest decimal literal is
read and the rest ignored, so `N:12abc` is 12 and `N:` or `N:abc` is NaN. `Infinity` reads as
an infinity.

Writing follows ECMAScript's `Number::toString`: the shortest digits that read back as the same
double, plain up to 21 integer digits and down to `0.000001`, in exponent form (`1e+21`,
`1.5e-7`) beyond. Limits:

- Upstream's vectors prove integers, `12.5`, `0.1`, `1e+21` and `1.5e-7`. The other layouts are
  tested against values worked from the specification, not against a JavaScript engine.
- NaN and the infinities are refused with `ValueError::NonFinite`. JavaScript would write
  `N:NaN`; no budget column holds one, so writing it would be a bug.
- Negative zero is written as `N:0`, as JavaScript does.

Amounts are integers and exact up to 2^53. Booleans and JSON are not values: send `1`/`0` and
JSON text.
