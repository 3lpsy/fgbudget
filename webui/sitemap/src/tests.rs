use crate::{Offered, Place, path};

#[test]
fn every_place_has_its_own_path_and_a_tab_to_light() {
    let mut paths: Vec<&str> = Place::SIDEBAR.iter().map(|place| place.path()).collect();
    paths.push(Place::More.path());
    paths.extend(Place::ADMIN.iter().map(|place| place.path()));
    let count = paths.len();
    paths.sort_unstable();
    paths.dedup();
    assert_eq!(paths.len(), count);
    for place in Place::MORE.into_iter().chain(Place::ADMIN) {
        assert_eq!(place.tab(), Place::More);
    }
    assert_eq!(Place::Inbox.tab(), Place::Inbox);
    assert_eq!(path::account("acct-1"), "/accounts/acct-1");
    assert_eq!(Place::Categories.tab(), Place::More);
    assert_eq!(path::category("cat-1"), "/categories/cat-1");
    assert_eq!(
        path::category_group("group-1"),
        "/categories/groups/group-1"
    );
    assert_eq!(
        path::transactions_in("cat-1"),
        "/transactions?category=cat-1"
    );
    assert_eq!(
        path::transactions_unfiled("2026-11", "2026-11"),
        "/transactions?needs=category&from=2026-11&to=2026-11"
    );
    assert_eq!(path::recurring("rec-1"), "/recurring/rec-1");
    assert_eq!(path::mail("mail-1"), "/mail/mail-1");
    assert_eq!(path::reference("ref-1"), "/reference/ref-1");
    assert_eq!(path::reference_job("job-1"), "/reference/jobs/job-1");
}

#[test]
fn optional_places_are_listed_only_where_the_server_has_them_on() {
    let none = Offered::default();
    let mail = Offered { mail: true, ..none };
    assert!(!Place::Recurring.is_listed(none) && !Place::Mail.is_listed(none));
    assert!(Place::Mail.is_listed(mail) && !Place::Recurring.is_listed(mail));
    let assistant = Offered {
        assistant: true,
        ..none
    };
    assert!(!Place::Assistant.is_listed(none) && Place::Assistant.is_listed(assistant));
    assert_eq!(Place::Assistant.tab(), Place::More);
    assert!(Place::Payees.is_listed(none));
    assert_eq!(Place::Mail.tab(), Place::More);
    let reference = Offered {
        reference: true,
        ..none
    };
    assert!(Place::Reference.is_listed(reference) && !Place::Reference.is_listed(mail));
}
