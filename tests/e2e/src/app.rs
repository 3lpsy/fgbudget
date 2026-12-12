//! What every journey starts from: the candidate server, a browser on its web UI at one
//! viewport, and the steps most journeys share.
use crate::{Browser, Outcome, Page, Server, server_binary, skip, ui_dir};

/// A screen size a journey runs at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Viewport {
    pub name: &'static str,
    pub width: u32,
    pub height: u32,
}

pub const PHONE: Viewport = Viewport {
    name: "phone",
    width: 390,
    height: 844,
};
/// Between the two: still the narrow layout, with room to spare.
pub const TABLET: Viewport = Viewport {
    name: "tablet",
    width: 768,
    height: 1024,
};

pub const DESKTOP: Viewport = Viewport {
    name: "desktop",
    width: 1440,
    height: 900,
};

pub struct App {
    /// The candidate this journey started; none when the journey serves the UI itself.
    server: Option<Server>,
    browser: Browser,
    pub viewport: Viewport,
}

impl App {
    /// The server and a browser at `viewport` on the budget. `None` when this machine lacks the
    /// candidate or the browser and neither is required.
    pub async fn start(viewport: Viewport) -> Option<Self> {
        let Some(binary) = server_binary() else {
            skip("no candidate server (FORGE_CI_INPUT_SERVER_PATH or FGBUDGET_E2E_BINARY)");
            return None;
        };
        let Some(ui_dir) = ui_dir() else {
            skip("no fixture bundle (dist-fixture/, dist/fixture/ or FGBUDGET_E2E_UI_DIR)");
            return None;
        };
        let server = Server::start(&binary, Some(&ui_dir))
            .await
            .unwrap_or_else(|error| panic!("{error}"));
        let browser = Browser::open(&server.base).await?;
        Some(Self::assemble(Some(server), browser, viewport).await)
    }

    /// A browser at `viewport` on a server the journey runs in its own process, at `base`.
    pub async fn over(base: &str, viewport: Viewport) -> Option<Self> {
        let browser = Browser::open(base).await?;
        Some(Self::assemble(None, browser, viewport).await)
    }

    /// As `over`, with Chrome flags the journey's fixture needs.
    pub async fn over_with(base: &str, viewport: Viewport, flags: &[&str]) -> Option<Self> {
        let browser = Browser::open_with(base, flags).await?;
        Some(Self::assemble(None, browser, viewport).await)
    }

    pub(crate) async fn assemble(
        server: Option<Server>,
        browser: Browser,
        viewport: Viewport,
    ) -> Self {
        let app = Self {
            server,
            browser,
            viewport,
        };
        let sized = app.page().viewport(viewport.width, viewport.height).await;
        sized.unwrap_or_else(|error| panic!("{error}"));
        app
    }

    /// Lets the journey provoke one API refusal without failing the console watch.
    pub fn expect_refusal(&self, path_suffix: &str, status: u16) {
        self.browser.expect_refusal(path_suffix, status);
    }

    pub fn page(&self) -> &Page {
        self.browser.page()
    }

    /// A second tab of the same browser at the same viewport: see `Browser::new_tab`.
    pub async fn new_tab(&self) -> Outcome<Page> {
        let tab = self.browser.new_tab().await?;
        tab.viewport(self.viewport.width, self.viewport.height)
            .await?;
        Ok(tab)
    }

    /// `dev-key` on the journey's own development server: see `Server::dev_token`.
    pub fn dev_token(&self, user: &str, is_session: bool) -> Outcome<String> {
        let server = self.server.as_ref();
        let server = server.ok_or("this journey did not start the server it runs on")?;
        server.dev_token(user, is_session)
    }

    pub fn is_phone(&self) -> bool {
        self.viewport == PHONE
    }

    /// Loads `path` and waits for the signed-in shell and its main content.
    pub async fn open(&self, path: &str) -> Outcome {
        self.page()
            .load(path, "document.querySelector('.app main#content > *')")
            .await
    }

    /// Saves evidence named after the step and the viewport, when a local run asks for it.
    pub async fn screenshot(&self, step: &str) -> Outcome {
        // A sheet rises and fades in; the picture is of where it settles.
        self.page().wait("document.getAnimations().every(a => a.playState !== 'running' || a.effect?.getTiming().iterations === Infinity)", "animations settle").await?;
        self.page()
            .screenshot(&format!("{step}-{}", self.viewport.name))
            .await
    }

    /// Ends the journey: the browser must close without console errors or requests beyond
    /// loopback, and the server must stop cleanly. A failure quotes the server's log.
    pub async fn finish(self, outcome: Outcome) {
        let closed = self.browser.close().await;
        let log = self.server.as_ref().map(Server::log).unwrap_or_default();
        let stopped = match self.server {
            Some(server) => server.stop().await,
            None => Ok(()),
        };
        outcome
            .and(closed)
            .and(stopped)
            .unwrap_or_else(|error| panic!("{error}\n--- server log ---\n{log}"));
    }
}
