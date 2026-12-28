# GraceRead evaluation

The default run is local. From the repository root, use the [T01 prerequisites](../../README.md), Python 3.11+, `strace` with syscall injection and an offline Cargo cache for the locked dependencies. The runner targets Arch Linux. It needs permission to trace its own child processes. A graphical session and an API key are unnecessary.

## Prepare and run

```sh
# Optional public download into the ignored cache. Requires curl.
python3 tests/evaluation/run.py --live fetch

# Full offline evaluation and runner tests
python3 tests/evaluation/run.py
python3 -m unittest discover -s tests/evaluation -v

# One local control that needs no public downloads
python3 tests/evaluation/run.py --fixture control
```

Choose an ID from the [fixture manifest](manifest.json) with `--fixture`. Use `--output DIRECTORY` to preserve a separate run. The runner writes `local.json` and `local.txt` under `tests/evaluation/reports/` by default. Fetch and Sarvam use distinct report names. Generated reports, source files and credentials stay out of Git.

**Offline provisioning.** Copy the pinned files to `tests/evaluation/cache/<id>.pdf` or `cache/olah.html` if you already have them. The fetch command downloads only missing public sources and never contacts Sarvam. A digest mismatch fails before import. Preserve a changed copy separately and review the revision and expectations before updating pins. The HTML pin covers the original markup only.

**Exit status.** Zero means every requested, available check passed. One means an evaluation failed. Two means invalid arguments, missing sources, unavailable prerequisites or a blocked row. Since T04, the pinned Olah essay runs the real static web adapter through the same traced probe as every other fixture, so its row must fully pass; only its browser-capture half stays recorded as pending T11 work, which never masks a failure. The `fetch` report covers source integrity only.

## What the checks mean

- [The local probe](probe.rs) runs as an exact ignored Rust test. It imports the pinned bytes into a new temporary library, uses the real SQLite, search, renderer and annotation paths, then closes the store and reimports under a new name. No benchmark branches ship with the app.
- Page counts and per-page word counts measure drift from the reference extractor. The runner checks ordered landmarks on specific pages, including a same-page pair. It requires unique whole-word matches, positive rectangle area, the original source identity, exact notes, restored ranges, quotes and position. The scan uses a page note. The damaged input must fail while preserving an existing populated library and its files.
- `unlocated_words` and `replacement_chars` expose extraction limitations. The counts and sampled passages cannot certify all notation, figures, tables or reading order. Independent human review and later journey steps remain pending. Recheck the references when changing parser versions. Do not automatically regenerate expectations from the implementation under test.
- The runner uses Cargo offline and traces each Rust test and its children. It denies socket creation, counts attempted IPv4 and IPv6 calls even on failure and checks the tracer against a denied socket before testing. If tracing fails the runner cannot report a successful network check. The [desktop test](../README.md) separately covers idle time, legacy preferences, keyring state and real process restarts.
- JSON includes the manifest and lockfile hashes, Git revision, environment, check statuses, fixture durations, child peak RSS and provider scope. Times include instrumentation. Release thresholds remain open. The output excludes document text, API credentials, raw request bodies, provider responses and absolute paths.

## Separate paid test

Only an explicit `python3 tests/evaluation/run.py --live sarvam` authorises one potentially billable request. It runs [a fixed synthetic evidence classification](live.rs) with the existing native credential store and Rust client. It accepts no document or custom prompt. Missing credentials block it. An interrupted request is never retried. A successful response verifies only that synthetic comparison. No model has been selected for V1 by this test.
