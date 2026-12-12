use std::sync::Arc;

use fgbudget_bridge_fixtures::{ACCOUNT, FILE, FOOD, FakeModel, Home, PETS, at};
use fgbudget_categorizer::{Categorizer, Endpoint, Settings};
use fgbudget_inbox::{Inbox, InboxSettings};
use fgbudget_mail::{Reason, State, set_mail_account};
use fgbudget_mail_intake::{Mail, MailSettings};
use fgbudget_reference::{
    ContextSettings, ContextSource, Lifespan, NewDocument, Source, clean_text, insert_document,
};
use serde_json::json;

const BODY: &str =
    "From: Willow Books <orders@willowbooks.test>\nDate: March 9, 2026\nTotal $18.25";

fn service(home: &Home, model: &FakeModel, enabled: bool, auto: bool) -> Mail {
    service_with(home, model, (enabled, auto), InboxSettings::default())
}

fn service_with(
    home: &Home,
    model: &FakeModel,
    (enabled, auto): (bool, bool),
    inbox_settings: InboxSettings,
) -> Mail {
    let categorizer = Categorizer::new(
        reqwest::Client::new(),
        Settings::new(Endpoint::parse(&model.url()).unwrap(), "category-model"),
    )
    .unwrap();
    let context = ContextSource::new(
        home.db.clone(),
        ContextSettings {
            context_chars: 1000,
            expiring_days: 7,
            dates: Default::default(),
        },
    );
    let inbox = Inbox::new(
        home.db.clone(),
        Arc::clone(&home.budgets),
        Some(categorizer),
        inbox_settings,
    )
    .unwrap()
    .with_reference(context);
    let mut settings = MailSettings::new(7, 0).unwrap();
    settings.analysis.categorization_enabled = enabled;
    settings.analysis.auto_apply = auto;
    settings.analysis.auto_confidence = 90;
    let parser = fgbudget_mail_read::ModelReader::new(
        reqwest::Client::new(),
        fgbudget_mail_read::ModelSettings::new(Settings::new(
            Endpoint::parse(&model.url()).unwrap(),
            "parser-model",
        )),
    )
    .unwrap();
    let (mail, _) = Mail::new(
        home.db.clone(),
        Arc::clone(&home.budgets),
        settings,
        None,
        Some(parser),
    );
    mail.with_categorization(Arc::new(inbox))
}

fn reply(model: &FakeModel, confidence: u8) {
    model.reply(
        "category_choice",
        json!({"category": FOOD, "confidence": confidence, "reason": "Reference purchase"}),
    );
}

#[tokio::test]
async fn analysis_uses_reference_context_and_keeps_unmatched_mail_for_review() {
    let home = Home::new().await;
    let model = FakeModel::start().await;
    reply(&model, 99);
    model.reply(
        "mail_reading",
        json!({
            "is_purchase": true, "is_refund": false, "merchant": "Willow Books", "total": "18.25",
            "currency": "USD", "date": "2026-03-09", "order_number": null,
            "lines": [{"text": "Recipe kit", "amount": "17.00"}],
            "charges": [{"text": "Tax", "amount": "1.25"}],
        }),
    );
    let now = at("2026-03-10");
    insert_document(
        &home.db,
        FILE,
        NewDocument {
            title: "Purchases".into(),
            source: Source::Paste,
            file_name: None,
            text: clean_text("Willowbooks cooking supplies", 1000).unwrap(),
            lifespan: Lifespan::Forever,
            context_terms: vec!["willow".into()],
            created_by: None,
        },
        10,
        now,
    )
    .await
    .unwrap();
    set_mail_account(&home.db, FILE, Some(ACCOUNT.into()), now)
        .await
        .unwrap();
    let mail = service(&home, &model, true, true);
    let message = mail
        .paste(
            FILE,
            (
                "Willow Books",
                Some("orders@willowbooks.test"),
                &format!("{BODY}\nRecipe kit 17.00\nTax 1.25"),
            ),
            now,
        )
        .await
        .unwrap();
    assert_eq!(
        (message.state, message.reason),
        (State::Attention, Some(Reason::NoMatch))
    );
    assert!(message.transaction_id.is_none());
    assert_eq!(message.choice.category_id.as_deref(), Some(FOOD));
    assert_eq!(model.calls("mail_reading"), 1);
    assert!(model.last_user_message().unwrap().contains("Recipe kit"));
    assert!(
        model
            .last_user_message()
            .unwrap()
            .contains("Willowbooks cooking supplies"),
        "{}",
        model.last_user_message().unwrap()
    );
}

#[tokio::test]
async fn matched_analysis_only_applies_with_opt_in_and_confidence_and_no_existing_category() {
    for (enabled, auto, confidence, original, expected) in [
        (false, false, 99, None, None),
        (true, false, 99, None, None),
        (true, true, 89, None, None),
        (true, true, 90, None, Some(FOOD)),
        (true, true, 99, Some(PETS), Some(PETS)),
    ] {
        let home = Home::new().await;
        let model = FakeModel::start().await;
        reply(&model, confidence);
        let id = home
            .enter("2026-03-09", -1825, Some("Willow Books"), original)
            .await;
        let mail = service(&home, &model, enabled, auto);
        let message = mail
            .paste(
                FILE,
                ("Willow Books", Some("orders@willowbooks.test"), BODY),
                at("2026-03-10"),
            )
            .await
            .unwrap();
        assert_eq!(message.state, State::Matched);
        assert_eq!(
            home.transaction(&id).await.unwrap().category.as_deref(),
            expected
        );
        assert_eq!(model.calls("category_choice"), usize::from(enabled));
        if enabled && expected != Some(FOOD) {
            assert!(message.pending_proposal);
        }
    }
}

#[tokio::test]
async fn ambiguous_matches_keep_the_suggestion_without_applying_it() {
    let home = Home::new().await;
    let model = FakeModel::start().await;
    reply(&model, 99);
    let one = home
        .enter("2026-03-09", -1825, Some("Willow Books"), None)
        .await;
    let two = home
        .enter("2026-03-09", -1825, Some("Willow Books"), None)
        .await;
    let mail = service(&home, &model, true, true);
    let message = mail
        .paste(
            FILE,
            ("Willow Books", Some("orders@willowbooks.test"), BODY),
            at("2026-03-10"),
        )
        .await
        .unwrap();
    assert_eq!(message.reason, Some(Reason::SeveralMatches));
    assert_eq!(message.choice.category_id.as_deref(), Some(FOOD));
    for id in [one, two] {
        assert!(home.transaction(&id).await.unwrap().category.is_none());
    }
}

#[tokio::test]
async fn mail_categorization_spends_none_of_the_questions_people_may_ask() {
    let home = Home::new().await;
    let model = FakeModel::start().await;
    reply(&model, 99);
    let one_a_minute = InboxSettings {
        suggest_per_minute: 1,
        ..InboxSettings::default()
    };
    let mail = service_with(&home, &model, (true, false), one_a_minute);
    for subject in ["Willow Books", "Willow Books, again"] {
        let pasted = (subject, Some("orders@willowbooks.test"), BODY);
        let message = mail.paste(FILE, pasted, at("2026-03-10")).await.unwrap();
        assert_eq!(
            message.choice.category_id.as_deref(),
            Some(FOOD),
            "{subject}"
        );
    }
    assert_eq!(model.calls("category_choice"), 2);
}
