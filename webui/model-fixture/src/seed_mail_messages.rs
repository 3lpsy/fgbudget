//! The household's fourteen messages, newest first: three matched, one made into a
//! transaction, six waiting for a reason each, one pending and three set aside.
use crate::mail_rows::MailRow;
use crate::mail_text::made_details;
use crate::seed_mail::{arrived, attachment, lines, read, row, tied, waiting};
use crate::state::State;
use fgbudget_webui_model::{MailIgnoredBy, MailMessage, MailReason, MailSource, MailState};

const PARCELBAY: &str = "Hi Robin,\n\nYour order PB-30418 has shipped.\n\n\
    Trail socks, 3 pack   24.00\nRain shell   72.00\n\nTotal: $96.00\nOrdered 2026-11-15";
const BRAMBLE: &str = "Thank you for shopping at Bramble Books.\n\nOrder 7731\n\
    The Quiet Orchard, paperback   19.00\nField Notes on Moss   10.00\n\nTotal 29.00";

fn ignored(message: MailMessage, by: MailIgnoredBy) -> MailMessage {
    MailMessage {
        state: MailState::Ignored,
        ignored_by: Some(by),
        ..message
    }
}

/// The ledger's transaction the Bramble Books rule made from its message, uncleared and not yet
/// seen at the bank, so it can still be taken back. It keeps the message's details.
fn made(state: &mut State, message: &MailMessage) -> String {
    let id = "tx-mail-bramble".to_owned();
    let details = made_details(message, Some(BRAMBLE));
    state
        .mail
        .set_details(&id, &details, "2026-11-12T08:05:02Z".to_owned());
    id
}

fn matched() -> [MailRow; 3] {
    let parcelbay = arrived(
        "mail-parcelbay",
        "2026-11-15T18:20:00Z",
        ("orders@parcelbay.example.test", "Parcelbay"),
        "Your Parcelbay order PB-30418 has shipped",
    );
    let parcelbay = MailMessage {
        order_number: Some("PB-30418".to_owned()),
        attachments: 1,
        ..read(parcelbay, Some(-9_600), 15)
    };
    let parcelbay = tied(parcelbay, MailState::Matched, "tx-parcelbay-1");
    let parcelbay = MailRow {
        lines: lines(&[("Trail socks, 3 pack", 2_400), ("Rain shell", 7_200)]),
        attachments: attachment("invoice-PB-30418.pdf", "application/pdf", 48_213),
        ..row(parcelbay, Some(PARCELBAY))
    };
    let harbor = arrived(
        "mail-harbor",
        "2026-11-14T16:45:00Z",
        ("receipts@harborhardware.example.test", "Harbor Hardware"),
        "Your receipt from Harbor Hardware",
    );
    let model = Some(MailSource::Model);
    let harbor = MailMessage {
        merchant_by: model,
        amount_by: model,
        date_by: model,
        ..read(harbor, Some(-3_500), 14)
    };
    let harbor = tied(harbor, MailState::Matched, "tx-harbor");
    let text = "Thanks for stopping by.\nHinges and wood glue\nAmount charged 35.00";
    let greenway = arrived(
        "mail-greenway",
        "2026-11-11T17:05:00Z",
        ("orders@greenway.example.test", "Greenway Co-op"),
        "Greenway Co-op order ready",
    );
    let greenway = tied(
        read(greenway, Some(-20_000), 11),
        MailState::Matched,
        "tx-greenway-2",
    );
    let packed = "Your weekly order is packed.\nTotal 200.00";
    [
        parcelbay,
        row(harbor, Some(text)),
        row(greenway, Some(packed)),
    ]
}

fn created(state: &mut State) -> MailRow {
    let bramble = arrived(
        "mail-bramble",
        "2026-11-12T08:05:00Z",
        ("shop@bramble.example.test", "Bramble Books"),
        "Bramble Books order 7731",
    );
    let bramble = MailMessage {
        order_number: Some("7731".to_owned()),
        category_id: Some("cat-hobbies".to_owned()),
        account_id: Some("acct-credit".to_owned()),
        rule_id: Some("mrule-bramble".to_owned()),
        ..read(bramble, Some(-2_900), 12)
    };
    let transaction_id = made(state, &bramble);
    let bramble = tied(bramble, MailState::Created, &transaction_id);
    MailRow {
        lines: lines(&[
            ("The Quiet Orchard, paperback", 1_900),
            ("Field Notes on Moss", 1_000),
        ]),
        ..row(bramble, Some(BRAMBLE))
    }
}

fn waiting_ones() -> [MailRow; 6] {
    let copper = arrived(
        "mail-copper",
        "2026-11-16T09:30:00Z",
        ("receipts@copperkettle.example.test", "Copper Kettle Cafe"),
        "Receipt from Copper Kettle Cafe",
    );
    let copper = waiting(read(copper, Some(-950), 16), MailReason::NoAccount);
    let saffron = arrived(
        "mail-saffron",
        "2026-11-13T21:10:00Z",
        ("hello@saffrontable.example.test", "Saffron Table"),
        "Your Saffron Table receipt",
    );
    let saffron = waiting(read(saffron, Some(-6_400), 13), MailReason::SeveralMatches);
    let saffron = MailRow {
        candidates: vec![
            "tx-saffron-bank".to_owned(),
            "tx-saffron-entered".to_owned(),
        ],
        ..row(
            saffron,
            Some("Dinner for two\nSubtotal 58.18\nTip 5.82\nTotal 64.00"),
        )
    };
    let tidewater = arrived(
        "mail-tidewater",
        "2026-11-12T07:30:00Z",
        (
            "no-reply@tidewaterpharmacy.example.test",
            "Tidewater Pharmacy",
        ),
        "Your prescription is ready for pickup",
    );
    let tidewater = waiting(read(tidewater, None, 12), MailReason::NoAmount);
    let kestrel = arrived(
        "mail-kestrel",
        "2026-11-11T19:00:00Z",
        ("orders@kestrel.example.test", "Kestrel Outfitters"),
        "Order confirmation K-5521",
    );
    let kestrel = MailMessage {
        order_number: Some("K-5521".to_owned()),
        ..waiting(read(kestrel, Some(-4_299), 11), MailReason::NoAccount)
    };
    let quill = arrived(
        "mail-quillmark",
        "2026-11-10T12:15:00Z",
        ("", ""),
        "Fwd: receipt",
    );
    let quill = MailMessage {
        attachments: 1,
        ..waiting(quill, MailReason::ModelFailed)
    };
    let quill = MailRow {
        attachments: attachment("receipt.jpg", "image/jpeg", 412_034),
        ..row(quill, Some("See the photo."))
    };
    let nimbus = arrived(
        "mail-nimbus",
        "2026-11-09T09:40:00Z",
        ("receipts@nimbuscoffee.example.test", "Nimbus Coffee"),
        "Your Nimbus Coffee receipt",
    );
    let nimbus = waiting(read(nimbus, Some(-1_250), 9), MailReason::Undone);
    [
        row(copper, Some("Pour over and a muffin\nTotal 9.50")),
        saffron,
        row(
            tidewater,
            Some("Your prescription is ready at the counter."),
        ),
        row(
            kestrel,
            Some("Order K-5521\nWool hat   42.99\nTotal: 42.99"),
        ),
        quill,
        row(nimbus, Some("Oat latte and a scone\nTotal 12.50")),
    ]
}

fn pending_and_aside() -> [MailRow; 4] {
    let vet = arrived(
        "mail-vet",
        "2026-11-16T07:55:00Z",
        ("billing@orchardvet.example.test", "Orchard Vet Clinic"),
        "Invoice 2211 from Orchard Vet Clinic",
    );
    let vet = MailMessage {
        category_id: Some("cat-pets".to_owned()),
        rule_id: Some("mrule-vet".to_owned()),
        attachments: 1,
        ..vet
    };
    let vet = MailRow {
        attachments: attachment("invoice-2211.pdf", "application/pdf", 91_877),
        ..row(
            vet,
            Some("Invoice 2211\nAnnual checkup for Pepper\nThe invoice is attached."),
        )
    };
    let newsletter = arrived(
        "mail-newsletter",
        "2026-11-14T06:00:00Z",
        ("news@fernhill.example.test", "Fernhill Market"),
        "Fernhill Market weekly newsletter",
    );
    let newsletter = MailMessage {
        rule_id: Some("mrule-newsletters".to_owned()),
        ..ignored(newsletter, MailIgnoredBy::Rule)
    };
    let delivery = arrived(
        "mail-delivery",
        "2026-11-13T10:20:00Z",
        ("updates@parcelbay.example.test", "Parcelbay"),
        "Your parcel is out for delivery",
    );
    let delivery = ignored(
        waiting(delivery, MailReason::NoAmount),
        MailIgnoredBy::Person,
    );
    let refused = arrived(
        "mail-refused",
        "2026-11-15T03:12:00Z",
        ("prizes@luckydraw.example.test", ""),
        "You have won a prize",
    );
    let refused = MailMessage {
        forwarder: None,
        ..ignored(refused, MailIgnoredBy::Refused)
    };
    [
        vet,
        row(
            newsletter,
            Some("This week: winter squash, cider and a soup recipe."),
        ),
        row(
            delivery,
            Some("Your parcel arrives today between 2 and 6 pm."),
        ),
        row(refused, None),
    ]
}

/// Every seeded message, newest first, and the transaction the created one made.
pub(super) fn messages(state: &mut State) -> Vec<MailRow> {
    let mut all: Vec<MailRow> = Vec::new();
    all.extend(matched());
    all.push(created(state));
    all.extend(waiting_ones());
    all.extend(pending_and_aside());
    all.sort_by(|a, b| b.message.received_at.cmp(&a.message.received_at));
    all
}
