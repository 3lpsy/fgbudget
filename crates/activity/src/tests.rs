use crate::{Activity, Features, JobState, jobs};

#[test]
fn a_job_is_listed_from_its_declaration_and_remembers_its_last_run() {
    let activity = Activity::new();
    assert!(activity.uptime_secs() < 60);
    activity.declare(jobs::BANK_SYNC, false);
    activity.declare(jobs::MAIL, true);
    let listed = activity.jobs();
    assert_eq!(
        listed.iter().map(|job| job.name).collect::<Vec<_>>(),
        [jobs::BANK_SYNC, jobs::MAIL]
    );
    assert!(!listed[0].is_enabled && listed[0].last_ok.is_none());

    activity.started(jobs::MAIL, 100);
    assert_eq!(activity.jobs()[1].running_since, Some(100));
    activity.finished(jobs::MAIL, 130, false);
    activity.scheduled(jobs::MAIL, Some(1_030));
    let mail = &activity.jobs()[1];
    assert_eq!(
        (mail.running_since, mail.last_run_at, mail.last_ok),
        (None, Some(130), Some(false))
    );
    assert_eq!(mail.next_run_at, Some(1_030));

    // A job nothing declared still shows once it runs.
    activity.finished(jobs::DECLARED, 140, true);
    assert_eq!(activity.jobs().len(), 3);
}

#[test]
fn a_watched_source_is_asked_each_time_and_listed_after_the_jobs_kept_here() {
    let activity = Activity::default();
    activity.declare(jobs::DECLARED, true);
    activity.watch(Box::new(|| {
        vec![JobState {
            name: jobs::SCHEDULE,
            is_enabled: true,
            running_since: None,
            last_run_at: Some(50),
            last_ok: Some(true),
            next_run_at: Some(950),
        }]
    }));
    let listed = activity.jobs();
    assert_eq!(
        listed.iter().map(|job| job.name).collect::<Vec<_>>(),
        [jobs::DECLARED, jobs::SCHEDULE]
    );
    assert_eq!(listed[1].next_run_at, Some(950));
}

#[test]
fn features_are_all_off_by_default_and_take_the_observing_switches() {
    let off = Features::default();
    assert!(!off.worker && !off.bank_sync && !off.categorizer && !off.auto_apply);
    assert!(!off.mail && !off.backups && !off.tracing && !off.rum);
    assert_eq!(off.model, None);
    let observed = Features {
        bank_sync: true,
        ..Features::default()
    }
    .observed(true, false);
    assert!(observed.bank_sync && observed.tracing && !observed.rum);
}
