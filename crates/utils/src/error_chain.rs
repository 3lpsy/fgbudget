use std::error::Error;

/// The most causes named: a chain this deep is a cycle or noise.
const MAX_CAUSES: usize = 8;

/// An error with every cause behind it, outermost first, joined by `: `. A cause whose text the
/// line already ends with is left out, so a transparent wrapper does not repeat itself.
pub fn error_chain(error: &(dyn Error + 'static)) -> String {
    let mut text = error.to_string();
    let mut cause = error.source();
    for _ in 0..MAX_CAUSES {
        let Some(current) = cause else { break };
        let line = current.to_string();
        if !text.ends_with(&line) {
            text.push_str(": ");
            text.push_str(&line);
        }
        cause = current.source();
    }
    text
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::fmt;

    use super::error_chain;

    #[derive(Debug)]
    struct Layer(&'static str, Option<Box<Layer>>);

    impl fmt::Display for Layer {
        fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
            formatter.write_str(self.0)
        }
    }

    impl Error for Layer {
        fn source(&self) -> Option<&(dyn Error + 'static)> {
            self.1
                .as_deref()
                .map(|cause| cause as &(dyn Error + 'static))
        }
    }

    #[test]
    fn the_chain_names_every_cause_once() {
        let disk = Layer("disk full", None);
        let write = Layer("write failed", Some(Box::new(disk)));
        let backup = Layer("backup failed", Some(Box::new(write)));
        assert_eq!(
            error_chain(&backup),
            "backup failed: write failed: disk full"
        );

        let same = Layer("disk full", Some(Box::new(Layer("disk full", None))));
        assert_eq!(error_chain(&same), "disk full");
    }
}
