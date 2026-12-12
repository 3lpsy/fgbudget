//! One household's whole journey on the real backend, at a phone's and a desktop's width:
//! the web UI the server embeds, signed in through a development session, with every write
//! followed by a check that the screen shows what a fresh GET answers.
mod ledger;
mod manage;
mod month;
mod setup;
pub(super) mod steps;
pub(super) mod sync;

use fgbudget_e2e::{App, DESKTOP, Outcome, PHONE, Reader, Viewport};

/// What the steps share: the app, a second reader of the API and the month the browser is in.
pub struct Journey {
    pub app: App,
    pub reader: Reader,
    pub month: String,
    pub next_month: String,
}

/// `YYYY-MM` of the browser's clock, `ahead` months on: the month the UI opens on.
async fn month_of(app: &App, ahead: u32) -> Outcome<String> {
    let script = format!(
        "(() => {{ const d = new Date(); d.setDate(1); d.setMonth(d.getMonth() + {ahead}); return d.getFullYear() + '-' + String(d.getMonth() + 1).padStart(2, '0'); }})()"
    );
    app.page().text(&script).await
}

async fn run(viewport: Viewport) {
    let Some((app, reader, token)) = App::start_live(viewport).await else {
        return;
    };
    let outcome = async {
        setup::sign_in(&app, &token).await?;
        let (month, next_month) = (month_of(&app, 0).await?, month_of(&app, 1).await?);
        let journey = Journey {
            app,
            reader,
            month,
            next_month,
        };
        let told = async {
            setup::accounts(&journey).await?;
            setup::categories(&journey).await?;
            setup::amounts(&journey).await?;
            ledger::add(&journey).await?;
            ledger::change(&journey).await?;
            month::moves(&journey).await?;
            month::hold(&journey).await?;
            month::other_months(&journey).await?;
            manage::close_and_reopen(&journey).await?;
            manage::payees(&journey).await?;
            manage::rules(&journey).await?;
            manage::reports(&journey).await?;
            manage::not_set_up(&journey).await?;
            manage::observed(&journey).await?;
            manage::another_client(&journey).await?;
            manage::uncategorized(&journey).await?;
            manage::upstream_client(&journey).await?;
            manage::api_keys(&journey).await?;
            manage::sign_out(&journey).await
        }
        .await;
        Ok::<_, String>((journey.app, told))
    }
    .await;
    match outcome {
        Ok((app, told)) => app.finish(told).await,
        Err(error) => panic!("{error}"),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn the_real_backend_journey_on_a_phone() {
    run(PHONE).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
#[ignore = "browser journey: the forge-ci browser gate or `just cargo-e2e` runs it"]
async fn the_real_backend_journey_on_a_desktop() {
    run(DESKTOP).await;
}
