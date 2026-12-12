# fgbudget-sync-proto

The protobuf messages of `POST /sync/sync`, field for field as upstream's `sync.proto`: tags,
types and the reserved tag 4 of `SyncRequest`. The structs are written by hand with prost's
derive, so there is no build script and no `protoc`.

- `SyncRequest`, `SyncResponse`, `MessageEnvelope`, `Message`, `EncryptedData`. Rust field names
  are snake case (`file_id` is `fileId`); only the tags reach the wire.
- `decode::<M>(bytes)` and `encode(&message)`. `DecodeError` says the bytes are not that message.
- Encoding writes fields in tag order and leaves out empty ones, which is what upstream's encoder
  does, so re-encoding a decoded message gives the same bytes for anything a client sends.

What the types do not say:

- An empty string is an absent `file_id`, `group_id`, `key_id` or `since`. The handler maps them.
- `MessageEnvelope.content` is an encoded `Message`, or an encoded `EncryptedData` when
  `is_encrypted` is set. The log stores those bytes as sent and never re-encodes them.
- `MessageEnvelope.timestamp` and `since` are plain strings here. `fgbudget-hlc` parses them.
- `decode` reads whatever it is given; the caller limits the body size.
