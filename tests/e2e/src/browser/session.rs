//! One headless Chrome per journey: a throwaway profile, no route off loopback, a guard that
//! fails the journey if the page tried one anyway, and a watch on its console.
use std::io;

use serde_json::json;
use thirtyfour::{DesiredCapabilities, prelude::*};

use super::console::Console;
use super::driver::ChromeDriver;
use super::guard::Guard;
use super::page::Page;
use crate::{Outcome, skip};

/// Every name resolves to nothing and every route goes through a dead proxy, except loopback.
const NETWORK: [&str; 3] = [
    "--proxy-server=http://127.0.0.1:9",
    "--proxy-bypass-list=localhost;127.0.0.1;[::1]",
    "--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE localhost, EXCLUDE 127.0.0.1",
];
const QUIET: [&str; 9] = [
    "--headless=new",
    "--no-sandbox",
    "--disable-dev-shm-usage",
    "--disable-gpu",
    "--disable-background-networking",
    "--disable-component-update",
    "--no-first-run",
    "--disable-default-apps",
    "--disable-sync",
];

pub struct Browser {
    page: Page,
    guard: Guard,
    console: Console,
    webdriver: WebDriver,
    _profile: tempfile::TempDir,
    _driver: ChromeDriver,
}

impl Browser {
    /// Opens Chrome at `base`; `None` when this machine has no chromedriver and none is required.
    pub async fn open(base: &str) -> Option<Self> {
        Self::open_with(base, &[]).await
    }

    /// The same browser with more Chrome flags, for a journey whose fixture needs one.
    pub async fn open_with(base: &str, flags: &[&str]) -> Option<Self> {
        let driver = match ChromeDriver::start() {
            Ok(driver) => driver,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                skip(&format!("no chromedriver (set CHROMEDRIVER): {error}"));
                return None;
            }
            Err(error) => panic!("chromedriver failed to start: {error}"),
        };
        Some(
            Self::connect(driver, base, flags)
                .await
                .unwrap_or_else(|error| panic!("{error}")),
        )
    }

    /// A loaded machine occasionally fails Chrome's first start, so session creation retries.
    async fn connect(driver: ChromeDriver, base: &str, flags: &[&str]) -> Outcome<Self> {
        let mut failures = vec![];
        for _ in 0..3 {
            match Self::session(&driver, flags).await {
                Ok((webdriver, profile)) => {
                    return Self::attach(driver, webdriver, profile, base).await;
                }
                Err(error) => failures.push(error),
            }
        }
        Err(format!("open the browser: {failures:?}"))
    }

    async fn session(
        driver: &ChromeDriver,
        flags: &[&str],
    ) -> Outcome<(WebDriver, tempfile::TempDir)> {
        let profile = tempfile::tempdir().map_err(|e| e.to_string())?;
        let mut caps = DesiredCapabilities::chrome();
        if let Ok(binary) = std::env::var("CHROME_BIN") {
            caps.set_binary(&binary).map_err(|e| e.to_string())?;
        }
        for arg in QUIET.iter().chain(&NETWORK) {
            caps.add_arg(arg).map_err(|e| e.to_string())?;
        }
        for flag in flags {
            caps.add_arg(flag).map_err(|e| e.to_string())?;
        }
        caps.add_arg(&format!("--user-data-dir={}", profile.path().display()))
            .map_err(|e| e.to_string())?;
        let webdriver = WebDriver::new(driver.url(), caps)
            .await
            .map_err(|e| e.to_string())?;
        Ok((webdriver, profile))
    }

    async fn attach(
        driver: ChromeDriver,
        webdriver: WebDriver,
        profile: tempfile::TempDir,
        base: &str,
    ) -> Outcome<Self> {
        close_other_tabs(&webdriver).await?;
        let cdp = webdriver
            .cdp()
            .connect()
            .await
            .map_err(|e| format!("attach CDP: {e}"))?;
        // Both watches subscribe before any domain is enabled, so neither misses an event.
        let guard = Guard::watch(cdp.subscribe_connection());
        let console = Console::watch(cdp.subscribe_connection());
        cdp.send_raw("Network.enable", json!({}))
            .await
            .map_err(|e| format!("Network.enable: {e}"))?;
        let page = Page::new(cdp, base).await?;
        Ok(Self {
            page,
            guard,
            console,
            webdriver,
            _profile: profile,
            _driver: driver,
        })
    }

    pub fn page(&self) -> &Page {
        &self.page
    }

    /// Opens a second tab of the same profile and stays on it: it shares the first tab's
    /// cookies and `localStorage` and has a `sessionStorage` of its own. A journey opens one.
    /// The console watch and the loopback guard do not follow it.
    pub async fn new_tab(&self) -> Outcome<Page> {
        let opened = self.webdriver.new_tab().await;
        let tab = opened.map_err(|e| format!("open a tab: {e}"))?;
        let switched = self.webdriver.switch_to_window(tab).await;
        switched.map_err(|e| format!("switch to the new tab: {e}"))?;
        Ok(Page::in_driver_tab(self.webdriver.cdp(), &self.page))
    }

    /// Lets the journey provoke one API refusal without failing the console watch.
    pub fn expect_refusal(&self, path_suffix: &str, status: u16) {
        self.console.expect_refusal(path_suffix, status);
    }

    /// Quits the browser, then fails if any request tried to leave loopback or any page of the
    /// journey logged an error.
    pub async fn close(self) -> Outcome {
        let quit = self
            .webdriver
            .quit()
            .await
            .map_err(|e| format!("quit the browser: {e}"));
        self.guard.verdict()?;
        self.console.verdict()?;
        quit
    }
}

/// The CDP session attaches to the first page target, so only the WebDriver's own tab may remain;
/// Chrome can open a new-tab page beside it.
async fn close_other_tabs(webdriver: &WebDriver) -> Outcome {
    let cdp = webdriver.cdp();
    let own = cdp
        .send_raw("Target.getTargetInfo", json!({}))
        .await
        .map_err(|e| format!("own tab: {e}"))?;
    let own = own["targetInfo"]["targetId"]
        .as_str()
        .ok_or("the WebDriver tab has no target id")?
        .to_owned();
    let targets = cdp
        .send_raw("Target.getTargets", json!({}))
        .await
        .map_err(|e| format!("tabs: {e}"))?;
    for target in targets["targetInfos"].as_array().into_iter().flatten() {
        let id = target["targetId"].as_str().unwrap_or_default();
        if target["type"] == "page" && id != own {
            cdp.send_raw("Target.closeTarget", json!({ "targetId": id }))
                .await
                .map_err(|e| format!("close a tab: {e}"))?;
        }
    }
    Ok(())
}
