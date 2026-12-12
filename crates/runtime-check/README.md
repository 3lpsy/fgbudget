# fgbudget-runtime-check

The harness of the two runtime gates. forge-ci hands it the exact `fgbudget-server` CI built,
alone (`test-runtime`) or inside the unpacked image (`test-runtime-image`); it starts that file
and checks what a deployment relies on. It builds nothing and is never shipped.

`fgbudget-runtime-check --request <path>` reads forge-ci's request (`bundle_root`, a private
`work_root`, `results_path` and the `inventory` of cases), runs as 10001:10001 and writes one
result per case.

The server is started as `serve --config <file>` with a cleared environment, a config of four
keys (`listen` on a free loopback port, `data_dir`, `actual_version`, `log.format`) and an empty
working directory it cannot write.

| Case | Checks |
|---|---|
| `health` | `GET /info` answers JSON with the configured Actual version |
| `ui` | `/` is the page with the Content-Security-Policy; `bootstrap.js`, `fgbudget.js`, the wasm module and the stylesheet are served with their types; a client route gets the page; a missing file is 404 |
| `data` | `server.db` is in the data directory, nothing but `server.lock` and `budgets` is beside it and the working directory is still empty |
| `reference-pdf` | The packaged executable installs its parser filter and extracts selectable text from an invented order |
| `layout` | Image only: the working directory is the image's `/var/empty`, and `FGBUDGET_DATA_DIR` and `TMPDIR` are `/data` |

After the cases the server gets SIGTERM and must exit cleanly within 15 seconds, so every run
also proves the graceful stop. A failure prints the last 4 KiB of the server's log.
