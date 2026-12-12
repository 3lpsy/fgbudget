use base64::Engine;

/// The only address the fixtures' sender policy admits.
pub const SENDER: &str = "robin@example.test";

/// What the receiving server prepends to a message it accepted, every verdict a pass.
const TRACE: &str = "Return-Path: <robin@example.test>\r\n\
X-SES-Spam-Verdict: PASS\r\n\
X-SES-Virus-Verdict: PASS\r\n\
Authentication-Results: amazonses.com;\r\n \
spf=pass (spfCheck: domain of example.test designates 192.0.2.10 as permitted sender; ok=1)\r\n \
client-ip=192.0.2.10; envelope-from=robin@example.test; helo=mail.example.test;\r\n \
dkim=pass header.i=@example.test;\r\n dmarc=pass header.from=example.test;\r\n";

/// A forwarded receipt as it lands in the bucket, from `from` with this Message-ID.
pub fn receipt_mail(from: &str, message_id: &str, body: &str) -> Vec<u8> {
    let body = body.replace('\n', "\r\n");
    format!(
        "{TRACE}From: Robin Example <{from}>\r\n\
         To: Receipts <receipts@in.example.test>\r\n\
         Subject: Fwd: Your receipt\r\n\
         Date: Mon, 9 Mar 2026 10:20:00 -0500\r\n\
         Message-ID: <{message_id}@example.test>\r\n\
         MIME-Version: 1.0\r\n\
         Content-Type: text/plain; charset=utf-8\r\n\r\n{body}\r\n"
    )
    .into_bytes()
}

/// A forwarded message with one file beside its text, as it lands in the bucket.
pub fn mail_with_file(
    from: &str,
    message_id: &str,
    body: &str,
    file: (&str, &str, &[u8]),
) -> Vec<u8> {
    let (name, content_type, bytes) = file;
    let body = body.replace('\n', "\r\n");
    let encoded = base64::engine::general_purpose::STANDARD.encode(bytes);
    format!(
        "{TRACE}From: Robin Example <{from}>\r\n\
         To: Receipts <receipts@in.example.test>\r\n\
         Subject: Fwd: Your receipt\r\n\
         Date: Mon, 9 Mar 2026 10:20:00 -0500\r\n\
         Message-ID: <{message_id}@example.test>\r\n\
         MIME-Version: 1.0\r\n\
         Content-Type: multipart/mixed; boundary=\"invented-boundary\"\r\n\r\n\
         --invented-boundary\r\n\
         Content-Type: text/plain; charset=utf-8\r\n\r\n{body}\r\n\
         --invented-boundary\r\n\
         Content-Type: {content_type}; name=\"{name}\"\r\n\
         Content-Disposition: attachment; filename=\"{name}\"\r\n\
         Content-Transfer-Encoding: base64\r\n\r\n{encoded}\r\n\
         --invented-boundary--\r\n"
    )
    .into_bytes()
}
