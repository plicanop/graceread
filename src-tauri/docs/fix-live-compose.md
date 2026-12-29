# Live Compose Edition failure diagnosis (2026-12-29)

Scope: `src-tauri/**` only. No live paid Sarvam request was made from this branch.

## Likely live failure seams fixed

1. **Unconditional `reasoning_effort` on `/v2/chat/completions`.**
   `sarvam/composition.rs` previously sent `"reasoning_effort": "low"` for
   `deepseekv4.1-flash-1214` by default. The field is now strictly opt-in via
   `GRACEREAD_COMPOSITION_REASONING_EFFORT` (`none|low|medium|high|max`).
   The default `/v2` request body contains only `model`, `messages`,
   `temperature`, `max_tokens` and `stream`. `sarvam-105b*` fallbacks still
   omit the field even when the env override is set. A rejected optional field
   surfaced as `400` and was mapped to the generic `InvalidScope` error.
2. **Strict JSON parsing of real DeepSeek output.**
   DeepSeek V4.1 Flash can wrap `message.content` in `<think>...</think>`
   blocks, markdown code fences (` ```json ` / ` ``` `) or minor prose.
   `composition::normalize_json_output` now strips leading think blocks and
   surrounding fences and extracts the outermost balanced `{ ... }` object
   before strict `serde_json` parsing. Evidence, anchor, schema, version and
   executable-content checks are unchanged; malformed or unclosed think output
   still fails as `Incomplete`.
3. **Timeouts too short for reasoning passes.**
   Composition HTTP requests now use a 180 second timeout
   (`sarvam::composition::COMPOSITION_TIMEOUT`) instead of 60 seconds. The
   pipeline per-pass timeout was also raised from 120 seconds to 180 seconds.
   Other endpoints retain the 60 second default.
4. **Chat-completions authentication and diagnostics.**
   `/v1` and `/v2` chat completion requests now send both
   `api-subscription-key` and OpenAI-compatible `Authorization: Bearer <key>`.
   Sarvam documentation states the subscription header is required and Bearer
   is additionally accepted; other endpoints (Document AI) keep only the
   subscription header. HTTP failures now emit a sanitized internal line
   (`graceread_provider_error status=... reason=... code=...`) and carry the
   HTTP status plus an allowlisted provider error code in the typed error
   message. Keys, request bodies, document text and arbitrary provider strings
   are never logged or echoed.

## Audited seams that were already correct

- **Keyring / connection test endpoint.** `sarvam_connect` only saves the key
  locally; the explicit connection test in `sarvam/scan.rs` already targets
  `v2/chat/completions` with `sarvam-105b-conversations`. Both are valid for a
  Token Factory key on `/v2`. The endpoint and model are now pinned by a
  regression test.
- **IPC -> preview -> start -> PassRequest intention flow.** `preview_action`
  validates and binds the optional trimmed intention (max 2000 UTF-8 bytes, no
  control characters), `start_job` consumes the single-use grant and persists
  the same scope, and the composition pipeline re-resolves the scope and puts
  the intention into the stable system prefix. A question-style Unicode
  intention regression test now covers preview through start.
- **Command wiring.** `jobs/commands.rs` creates the keyring credential store
  with `com.graceread.app`, uses `SarvamCompositionTransport` for composition
  jobs, and the runner emits typed job/progress events. No scope or key
  mismatch was found.

## Limitations and unverified items

- The local DB path supplied in the task points at an SQLite `-shm` sidecar,
  not the main database file, so the historical job error row could not be
  inspected. Root causes above are based on code audit and provider docs.
- No live API call was authorised or made. Confirming which provider error
  occurred in the two failed live runs still requires an authorised live
  composition retry with the saved key.
- The provider may still return reasoning in `choices[0].message.reasoning_content`
  separately; this branch only normalizes `<think>` blocks if they appear in
  `content`.
- `GRACEREAD_COMPOSITION_REASONING_EFFORT` remains opt-in; default reasoning
  effort is whatever the provider chooses when the field is omitted.
