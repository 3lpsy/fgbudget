//! Messages built here, as an inbound mail service would store them. Every name, address and
//! merchant is invented.

use std::time::{Duration, Instant};

use chrono::{NaiveDate, TimeZone, Utc};

use crate::message::html::to_text;
use crate::message::{
    Allowlist, AttachmentKind, BodySource, Check, Email, MessageError, MessageLimits, PolicyError,
    Rejection, SenderPolicy, Verdict, admit, head, parse,
};

/// What the receiving server prepends to a message it accepted.
const TRACE: &str = "Return-Path: <robin@example.test>\r\n\
X-SES-Spam-Verdict: PASS\r\n\
X-SES-Virus-Verdict: PASS\r\n\
Authentication-Results: amazonses.com;\r\n \
spf=pass (spfCheck: domain of example.test designates 192.0.2.10 as permitted sender; ok=1)\r\n \
client-ip=192.0.2.10; envelope-from=robin@example.test; helo=mail.example.test;\r\n \
dkim=pass header.i=@example.test;\r\n dmarc=pass header.from=example.test;\r\n";

const HEADERS: &str = "From: Robin Example <Robin@Example.test>\r\n\
To: Receipts <receipts@in.example.test>\r\n\
Subject: Fwd: Your Pelican Grocery receipt\r\n\
Date: Mon, 9 Mar 2026 10:20:00 -0500\r\n\
Message-ID: <abc123@example.test>\r\n\
MIME-Version: 1.0\r\n";

const PLAIN: &str = "Content-Type: text/plain; charset=utf-8\r\n\r\n";

const FORWARD: &str = "Here you go\r\n\r\n\
---------- Forwarded message ---------\r\n\
From: Pelican Grocery <receipts@pelican.example.test>\r\n\
Date: Mon, Mar 9, 2026 at 10:15 AM\r\n\
Subject: Your receipt\r\n\
To: <robin@example.test>\r\n\r\n\
Pelican Grocery\r\nOat milk 3.49\r\nTotal $42.17\r\n";

fn raw(trace: &str, headers: &str, rest: &str) -> Vec<u8> {
    format!("{trace}{headers}{rest}").into_bytes()
}

fn email(trace: &str, headers: &str, rest: &str) -> Email {
    parse(&raw(trace, headers, rest), &MessageLimits::default()).unwrap()
}

fn plain(body: &str) -> Email {
    email(TRACE, HEADERS, &format!("{PLAIN}{body}"))
}

fn policy() -> SenderPolicy {
    SenderPolicy::new(Allowlist::new(&["Robin@example.test"]).unwrap())
}

fn judged(trace: &str, headers: &str) -> Result<(), Rejection> {
    admit(
        &email(trace, headers, &format!("{PLAIN}hello\r\n")).head,
        &policy(),
    )
}

#[test]
fn a_plain_message_gives_headers_and_text() {
    let email = plain("Pelican Grocery\r\n\r\nOat milk   3.49\r\nTotal $42.17\r\n");
    let from = email.head.from.as_ref().unwrap();
    assert_eq!(from.address, "robin@example.test");
    assert_eq!(from.name.as_deref(), Some("Robin Example"));
    assert_eq!(
        email.head.envelope_from.as_deref(),
        Some("robin@example.test")
    );
    assert_eq!(email.to, ["receipts@in.example.test"]);
    assert_eq!(email.subject, "Fwd: Your Pelican Grocery receipt");
    let sent = Utc.with_ymd_and_hms(2026, 3, 9, 15, 20, 0).unwrap();
    assert_eq!(email.date, Some(sent));
    assert_eq!(email.message_id.as_deref(), Some("abc123@example.test"));
    assert_eq!(email.body.source, BodySource::Plain);
    assert_eq!(
        email.body.text,
        "Pelican Grocery\nOat milk 3.49\nTotal $42.17"
    );
    assert!(!email.body.is_truncated);
    assert_eq!(email.forwarded, None);
    assert!(email.attachments.is_empty());
    assert_eq!(admit(&email.head, &policy()), Ok(()));
}

#[test]
fn an_html_only_message_is_reduced_to_its_text() {
    let html = "Content-Type: text/html; charset=utf-8\r\n\r\n\
<html><head><title>Receipt</title><style>.x{color:red}</style></head><body>\
<SCRIPT>alert('run me')</SCRIPT><h1>Lantern Coffee</h1>\
<table><tr><td>Latte</td><td>&#36;4.50</td></tr><tr><td>Total</td><td>$4.50</td></tr></table>\
<img src=\"https://tracker.example.test/pixel.gif\">\
<p>Thanks &amp; see you soon&nbsp;!</p><!-- hidden note --></body></html>\r\n";
    let email = email(TRACE, HEADERS, html);
    assert_eq!(email.body.source, BodySource::Html);
    assert_eq!(
        email.body.text,
        "Lantern Coffee\nLatte $4.50\nTotal $4.50\nThanks & see you soon !"
    );
}

#[test]
fn markup_never_survives_reduction() {
    assert_eq!(to_text("a<br>b<br/>c"), "a\nb\nc");
    assert_eq!(to_text("<style>p{}</style>kept<script>x()"), "kept");
    assert_eq!(to_text("kept <a href=\"https://x.example.test\""), "kept ");
    assert_eq!(
        to_text("1 &lt; 2 &copy; &#x24;5 &#0; &"),
        "1 < 2 &copy; $5 &#0; &"
    );
    assert_eq!(
        to_text("<header>shown</header><head>hidden</head>"),
        "shown"
    );
}

#[test]
fn a_forwarded_message_names_its_original_sender_and_date() {
    let forwarded = plain(FORWARD).forwarded.unwrap();
    assert_eq!(
        forwarded.sender.as_deref(),
        Some("receipts@pelican.example.test")
    );
    assert_eq!(forwarded.sender_name.as_deref(), Some("Pelican Grocery"));
    assert_eq!(forwarded.date, NaiveDate::from_ymd_opt(2026, 3, 9));
    assert_eq!(forwarded.subject.as_deref(), Some("Your receipt"));

    // The block some clients write without a marker line, here quoted and emphasised.
    let bare = plain(
        "> *From:* Lantern Coffee [mailto:hello@lantern.example.test]\r\n\
         > *Sent:* Sunday, March 8, 2026 9:00 AM\r\n> *To:* Robin\r\n\
         > *Subject:* Receipt\r\n\r\nLatte 4.50\r\n",
    )
    .forwarded
    .unwrap();
    assert_eq!(bare.sender.as_deref(), Some("hello@lantern.example.test"));
    assert_eq!(bare.sender_name.as_deref(), Some("Lantern Coffee"));
    assert_eq!(bare.date, NaiveDate::from_ymd_opt(2026, 3, 8));
    assert_eq!(bare.subject.as_deref(), Some("Receipt"));
}

#[test]
fn a_forward_as_attachment_is_read_from_the_attached_headers() {
    let rest = "Content-Type: multipart/mixed; boundary=\"fw\"\r\n\r\n\
--fw\r\nContent-Type: text/plain\r\n\r\nsee attached\r\n\
--fw\r\nContent-Type: message/rfc822\r\n\r\n\
From: Lantern Coffee <hello@lantern.example.test>\r\n\
Date: Sun, 8 Mar 2026 09:00:00 +0000\r\n\
Subject: Your Lantern receipt\r\n\
Content-Type: text/plain\r\n\r\nLatte 4.50\r\n\
--fw--\r\n";
    let email = email(TRACE, HEADERS, rest);
    let forwarded = email.forwarded.unwrap();
    assert_eq!(
        forwarded.sender.as_deref(),
        Some("hello@lantern.example.test")
    );
    assert_eq!(forwarded.sender_name.as_deref(), Some("Lantern Coffee"));
    assert_eq!(forwarded.date, NaiveDate::from_ymd_opt(2026, 3, 8));
    assert_eq!(email.body.text, "see attached");
    assert_eq!(email.attachments.len(), 1);
    assert_eq!(email.attachments[0].kind, AttachmentKind::Message);
    assert_eq!(email.attachments[0].bytes, None);
}

fn with_pdf() -> String {
    "Content-Type: multipart/mixed; boundary=\"b1\"\r\n\r\n\
--b1\r\nContent-Type: text/plain; charset=utf-8\r\n\r\nReceipt attached.\r\n\
--b1\r\nContent-Type: application/pdf; name=\"receipt.pdf\"\r\n\
Content-Disposition: attachment; filename=\"receipt.pdf\"\r\n\
Content-Transfer-Encoding: base64\r\n\r\nJVBERi0xLjQKJWZha2UK\r\n\
--b1\r\nContent-Type: application/zip\r\n\
Content-Disposition: attachment; filename=\"extra.zip\"\r\n\
Content-Transfer-Encoding: base64\r\n\r\nUEsDBA==\r\n\
--b1--\r\n"
        .to_owned()
}

#[test]
fn attachments_are_listed_and_only_pdf_and_image_bytes_are_kept() {
    let email = email(TRACE, HEADERS, &with_pdf());
    assert_eq!(email.body.text, "Receipt attached.");
    let [pdf, zip] = email.attachments.as_slice() else {
        panic!("two attachments expected");
    };
    assert_eq!(pdf.name.as_deref(), Some("receipt.pdf"));
    assert_eq!(pdf.content_type, "application/pdf");
    assert_eq!(pdf.kind, AttachmentKind::Pdf);
    assert_eq!(pdf.size, 15);
    assert_eq!(pdf.bytes.as_deref(), Some(b"%PDF-1.4\n%fake\n".as_slice()));
    assert!(format!("{pdf:?}").ends_with("size: 15, has_bytes: true }"));
    assert_eq!(zip.name.as_deref(), Some("extra.zip"));
    assert_eq!(zip.kind, AttachmentKind::Other);
    assert_eq!((zip.size, zip.bytes.as_ref()), (4, None));

    let limits = MessageLimits {
        max_attachment_bytes: 8,
        ..MessageLimits::default()
    };
    let small = parse(&raw(TRACE, HEADERS, &with_pdf()), &limits).unwrap();
    assert_eq!(
        (
            small.attachments[0].size,
            small.attachments[0].bytes.as_ref()
        ),
        (15, None)
    );
}

#[test]
fn an_oversized_or_empty_message_is_refused_unparsed() {
    let limits = MessageLimits {
        max_bytes: 1024,
        ..MessageLimits::default()
    };
    let big = raw(TRACE, HEADERS, &format!("{PLAIN}{}", "x".repeat(2000)));
    assert_eq!(parse(&big, &limits), Err(MessageError::TooLarge(1024)));
    assert_eq!(parse(b"", &limits), Err(MessageError::Empty));
    let zero = MessageLimits {
        max_depth: 0,
        ..MessageLimits::default()
    };
    assert!(matches!(parse(&big, &zero), Err(MessageError::Limit(_))));
}

#[test]
fn a_long_body_is_cut_and_marked() {
    let limits = MessageLimits {
        max_body_chars: 20,
        ..MessageLimits::default()
    };
    let message = raw(
        TRACE,
        HEADERS,
        &format!("{PLAIN}first line\r\nsecond\r\nthird line\r\n"),
    );
    let body = parse(&message, &limits).unwrap().body;
    assert_eq!(body.text, "first line\nsecond");
    assert!(body.is_truncated);
}

/// `depth` multiparts, one inside the other, around one text part.
fn nested(depth: usize) -> String {
    let mut part = "Content-Type: text/plain\r\n\r\ndeep\r\n".to_owned();
    for level in (0..depth).rev() {
        let boundary = format!("lvl{level:02}x");
        part = format!(
            "Content-Type: multipart/mixed; boundary=\"{boundary}\"\r\n\r\n\
             --{boundary}\r\n{part}--{boundary}--\r\n"
        );
    }
    part
}

#[test]
fn deep_nesting_and_many_parts_are_refused() {
    let limits = MessageLimits::default();
    let shallow = parse(&raw(TRACE, HEADERS, &nested(3)), &limits).unwrap();
    assert_eq!(shallow.body.text, "deep");
    let deep = parse(&raw(TRACE, HEADERS, &nested(12)), &limits);
    assert_eq!(deep, Err(MessageError::TooDeep(8)));

    let mut many = "Content-Type: multipart/mixed; boundary=\"m\"\r\n\r\n".to_owned();
    for _ in 0..70 {
        many += "--m\r\nContent-Type: text/plain\r\n\r\npart\r\n";
    }
    many += "--m--\r\n";
    let refused = parse(&raw(TRACE, HEADERS, &many), &limits);
    assert_eq!(refused, Err(MessageError::TooManyParts(64)));
}

// One header per level names an attached message, so 50000 levels fit in under 2 MB. The parser
// builds them all before any bound is checked: dropping them must not recurse once per level.
#[test]
fn messages_attached_fifty_thousand_deep_are_refused_without_overflowing_the_stack() {
    let mut deep = "Content-Type: message/rfc822\r\n\r\n".repeat(50_000);
    deep += "Subject: innermost\r\n\r\nreceipt\r\n";
    let refused = parse(&raw(TRACE, HEADERS, &deep), &MessageLimits::default());
    assert_eq!(refused, Err(MessageError::TooDeep(8)));
}

#[test]
fn a_sender_outside_the_allowlist_is_rejected() {
    let stranger = HEADERS.replace("Robin@Example.test", "mallory@elsewhere.example.test");
    assert_eq!(judged(TRACE, &stranger), Err(Rejection::SenderNotAllowed));
    // An allowlisted From with someone else's envelope is not the allowlisted sender.
    let envelope = TRACE.replace("<robin@example.test>", "<mallory@elsewhere.example.test>");
    assert_eq!(
        judged(&envelope, HEADERS),
        Err(Rejection::EnvelopeNotAllowed)
    );
    let two = HEADERS.replace(
        "<Robin@Example.test>",
        "<robin@example.test>, mallory@elsewhere.example.test",
    );
    assert_eq!(judged(TRACE, &two), Err(Rejection::SenderMissing));
    let twice = format!("From: mallory@elsewhere.example.test\r\n{HEADERS}");
    assert_eq!(judged(TRACE, &twice), Err(Rejection::SenderMissing));
    let none = HEADERS.replace("From: Robin Example <Robin@Example.test>\r\n", "");
    assert_eq!(judged(TRACE, &none), Err(Rejection::SenderMissing));
}

#[test]
fn every_recorded_verdict_must_pass() {
    assert_eq!(judged(TRACE, HEADERS), Ok(()));
    let cases = [
        (
            "X-SES-Spam-Verdict: PASS",
            "X-SES-Spam-Verdict: FAIL",
            Check::Spam,
        ),
        (
            "X-SES-Spam-Verdict: PASS",
            "X-SES-Spam-Verdict: GRAY",
            Check::Spam,
        ),
        (
            "X-SES-Virus-Verdict: PASS",
            "X-SES-Virus-Verdict: PROCESSING_FAILED",
            Check::Virus,
        ),
        ("spf=pass", "spf=softfail", Check::Spf),
        ("dkim=pass", "dkim=fail", Check::Dkim),
        ("dmarc=pass", "dmarc=none", Check::Dmarc),
    ];
    for (from, to, check) in cases {
        let trace = TRACE.replace(from, to);
        assert_eq!(
            judged(&trace, HEADERS),
            Err(Rejection::VerdictNotPass(check)),
            "{to}"
        );
    }
}

#[test]
fn verdicts_a_sender_wrote_do_not_count() {
    // The sender's own headers sit below the receiving server's and claim a pass.
    let forged = format!(
        "{HEADERS}X-SES-Spam-Verdict: PASS\r\n\
         Authentication-Results: amazonses.com; dmarc=pass header.from=example.test\r\n"
    );
    let failed = TRACE.replace("dmarc=pass", "dmarc=fail");
    assert_eq!(
        judged(&failed, &forged),
        Err(Rejection::VerdictNotPass(Check::Dmarc))
    );
    let spam = TRACE.replace("X-SES-Spam-Verdict: PASS", "X-SES-Spam-Verdict: FAIL");
    let email = email(&spam, &forged, &format!("{PLAIN}hello\r\n"));
    assert_eq!(email.head.verdicts.spam, Some(Verdict::Conflicting));
    assert_eq!(
        admit(&email.head, &policy()),
        Err(Rejection::VerdictNotPass(Check::Spam))
    );
    // Without the receiving server's own results, a sender's claim of a pass is no verdict.
    let unvouched = TRACE.replace("amazonses.com;", "mx.elsewhere.example.test;");
    let claimed = format!(
        "{HEADERS}X-SES-SPF-Verdict: PASS\r\nX-SES-DKIM-Verdict: PASS\r\n\
         X-SES-DMARC-Verdict: PASS\r\n"
    );
    assert_eq!(
        judged(&unvouched, &claimed),
        Err(Rejection::VerdictMissing(Check::Dmarc))
    );
}

#[test]
fn headers_past_their_limit_are_refused_before_they_are_parsed() {
    let limits = MessageLimits::default();
    let filler = "X-Filler: a\r\n".repeat(limits.max_header_bytes / 13 + 1);
    let padded = raw(
        TRACE,
        &format!("{HEADERS}{filler}"),
        &format!("{PLAIN}hello\r\n"),
    );
    let refused = MessageError::HeadersTooLarge(limits.max_header_bytes);
    assert_eq!(head(&padded, &limits), Err(refused.clone()));
    assert_eq!(parse(&padded, &limits), Err(refused));
    // A long body is not a long header block, whatever its line ends.
    let body = format!("{PLAIN}{}", "x\r\n".repeat(limits.max_header_bytes));
    let long = raw(TRACE, HEADERS, &body);
    assert_eq!(
        head(&long, &limits).map(|head| head.from.is_some()),
        Ok(true)
    );
    let bare = String::from_utf8(long).unwrap().replace("\r\n", "\n");
    assert!(head(bare.as_bytes(), &limits).is_ok());
}

// Each `&` once looked for its `;` through the rest of the text: quadratic in a run of them.
#[test]
fn a_run_of_ampersands_is_reduced_in_linear_time() {
    let markup = "&".repeat(1 << 20);
    let started = Instant::now();
    let text = to_text(&markup);
    let spent = started.elapsed();
    assert_eq!(text.len(), markup.len());
    assert!(spent < Duration::from_secs(3), "{spent:?}");
}

#[test]
fn missing_verdicts_are_refused_unless_the_policy_allows() {
    let envelope_only = "Return-Path: <robin@example.test>\r\n";
    assert_eq!(
        judged(envelope_only, HEADERS),
        Err(Rejection::VerdictMissing(Check::Spam))
    );
    // Another server's word about DMARC is not the receiving server's.
    let other = TRACE.replace("amazonses.com;", "mx.elsewhere.example.test;");
    assert_eq!(
        judged(&other, HEADERS),
        Err(Rejection::VerdictMissing(Check::Dmarc))
    );

    let message = email(envelope_only, HEADERS, &format!("{PLAIN}hello\r\n"));
    let lenient = policy().with_required_verdicts(false);
    assert_eq!(admit(&message.head, &lenient), Ok(()));
    let renamed = policy()
        .with_authserv_id("MX.elsewhere.example.test")
        .unwrap();
    let message = email(&other, HEADERS, &format!("{PLAIN}hello\r\n"));
    assert_eq!(admit(&message.head, &renamed), Ok(()));
}

#[test]
fn a_policy_is_checked_when_it_is_built() {
    let none: [&str; 0] = [];
    assert_eq!(Allowlist::new(&none), Err(PolicyError::AllowlistCount(50)));
    for entry in [
        "@example.test",
        "robin",
        "Robin <robin@example.test>",
        "a@b",
        "a b@example.test",
    ] {
        assert_eq!(
            Allowlist::new(&[entry]),
            Err(PolicyError::Address),
            "{entry}"
        );
    }
    assert_eq!(
        policy().with_authserv_id("a;b"),
        Err(PolicyError::AuthservId)
    );
    assert_eq!(policy().with_authserv_id(" "), Err(PolicyError::AuthservId));
}
