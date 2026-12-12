use opentelemetry_sdk::error::OTelSdkError;

/// The export failures since the last batch that went through. One outage is one warning
/// when it begins, one more each time its length doubles, and one line when it ends.
#[derive(Debug, Default)]
pub(crate) struct Outage {
    failed_batches: u64,
    dropped_spans: u64,
}

/// Why a batch did not reach the collector, in a few words. Never a header or a URL.
pub(crate) fn reason(error: &OTelSdkError) -> String {
    if let OTelSdkError::InternalFailure(text) = error {
        text.clone()
    } else if matches!(error, OTelSdkError::Timeout(_)) {
        "no answer within the export deadline".to_owned()
    } else {
        "the exporter is shut down".to_owned()
    }
}

impl Outage {
    /// A batch of `spans` was lost. `host` is the collector's, as configured.
    pub(crate) fn failed(&mut self, host: &str, error: &OTelSdkError, spans: u64) {
        self.failed_batches += 1;
        self.dropped_spans += spans;
        if self.failed_batches.is_power_of_two() {
            tracing::warn!(
                endpoint_host = host,
                reason = %reason(error),
                failed_batches = self.failed_batches,
                dropped_spans = self.dropped_spans,
                "Telemetry export failed"
            );
        }
    }

    /// A batch went through: says so once if batches before it were lost.
    pub(crate) fn exported(&mut self, host: &str) {
        if self.failed_batches > 0 {
            tracing::info!(
                endpoint_host = host,
                failed_batches = self.failed_batches,
                dropped_spans = self.dropped_spans,
                "Telemetry export recovered"
            );
            *self = Self::default();
        }
    }

    #[cfg(test)]
    pub(crate) fn failed_batches(&self) -> u64 {
        self.failed_batches
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use fgbudget_logging::{Level, LogBuffer, LogQuery};
    use opentelemetry_sdk::error::OTelSdkError;

    use super::Outage;

    #[test]
    fn an_outage_is_a_few_lines_that_say_where_why_and_how_much() {
        let buffer = Arc::new(LogBuffer::new(1_000, 1024 * 1024));
        let _guard = fgbudget_logging::capture(buffer.clone());
        let mut outage = Outage::default();
        // Nothing was lost, so there is nothing to recover from.
        outage.exported("collector.example");
        let refused = OTelSdkError::InternalFailure("the collector answered 503".to_owned());
        for _ in 0..9 {
            outage.failed("collector.example", &refused, 32);
        }
        outage.failed(
            "collector.example",
            &OTelSdkError::Timeout(Duration::from_secs(2)),
            4,
        );
        assert_eq!(outage.failed_batches(), 10);
        outage.exported("collector.example");
        outage.exported("collector.example");
        let mut lines = buffer.search(&LogQuery::default(), 0, 100).0;
        lines.reverse();
        // Batches 1, 2, 4 and 8 of ten are said, then the recovery, once.
        let said: Vec<(Level, &str, u64)> = lines
            .iter()
            .map(|line| {
                let failed = line.fields["failed_batches"].as_u64().unwrap();
                (line.level, line.message.as_str(), failed)
            })
            .collect();
        assert_eq!(
            said,
            vec![
                (Level::Warn, "Telemetry export failed", 1),
                (Level::Warn, "Telemetry export failed", 2),
                (Level::Warn, "Telemetry export failed", 4),
                (Level::Warn, "Telemetry export failed", 8),
                (Level::Info, "Telemetry export recovered", 10),
            ]
        );
        assert_eq!(lines[0].fields["endpoint_host"], "collector.example");
        assert_eq!(lines[0].fields["reason"], "the collector answered 503");
        assert_eq!(lines[0].fields["dropped_spans"], 32);
        assert_eq!(lines[4].fields["dropped_spans"], 292);
        assert_eq!(outage.failed_batches(), 0);
    }
}
