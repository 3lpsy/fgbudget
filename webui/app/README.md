# fgbudget-webui-app

The browser entry point: the backend provider above the router.

- `src/source.rs` chooses the backend: the HTTP client of the server the page came from. Built
  with the `fixture` feature it is `FixtureBackend`, an invented household in memory, where
  `?as=` selects a scenario: `default`, `signed-out`, `empty`, `newcomer`, `reader`, `member`,
  `basic`, `payments`, `large`, `abroad` or `failing`. The server never embeds that build.
- `index.html`, `bootstrap.js` and `assets/` are the static half of the bundle.
  `ci/webui/build.sh` builds this crate for `wasm32-unknown-unknown`, runs `wasm-bindgen` and
  publishes everything to `dist/`, which the server embeds (`build.sh fixture` writes the
  browser-journey bundle to `dist-fixture/`; `build.sh preview` writes a fast incremental bundle
  to `dist-preview/` for local previews and screenshots).
- The server's Content-Security-Policy allows no inline script or style, so the page boots from
  `bootstrap.js`, every style is a class in `assets/fg.css`, and bars and charts are SVG
  attributes.
