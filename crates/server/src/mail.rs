use fgbudget_handlers::AppState;
use fgbudget_handlers_mail::wish::{deliver, recover};
use fgbudget_worker::Worker;
use std::time::Duration;

/// Files the proposals received mail asks for, one at a time, for as long as the server runs.
pub(crate) fn keep_filing_wishes(state: &AppState, worker: &Worker) {
    let Some(mut wishes) = worker.take_mail_wishes() else {
        return;
    };
    let state = state.clone();
    tokio::spawn(async move {
        let mut retry = tokio::time::interval(Duration::from_secs(60));
        retry.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                _ = retry.tick() => recover(&state).await,
                wish = wishes.recv() => match wish {
                    Some(wish) => deliver(&state, wish).await,
                    None => return,
                }
            }
        }
    });
}
