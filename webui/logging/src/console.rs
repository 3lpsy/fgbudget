use log::{Level, LevelFilter, Log, Metadata, Record};

struct BrowserLogger;

impl Log for BrowserLogger {
    fn enabled(&self, metadata: &Metadata<'_>) -> bool {
        metadata.level() <= Level::Info
    }

    fn log(&self, record: &Record<'_>) {
        #[cfg(target_arch = "wasm32")]
        {
            if !self.enabled(record.metadata()) {
                return;
            }
            let message = format!("{}: {}", record.target(), record.args()).into();
            match record.level() {
                Level::Error => {
                    web_sys::console::error_1(&message);
                    crate::rum::report(&crate::report::Report::logged(record));
                }
                Level::Warn => web_sys::console::warn_1(&message),
                _ => web_sys::console::info_1(&message),
            }
        }
        #[cfg(not(target_arch = "wasm32"))]
        let _ = record;
    }

    fn flush(&self) {}
}

/// Installs the browser console sink and the panic report once. Monitoring, when on, receives
/// each panic and error record with its message and location; the console keeps its own copy.
pub fn init() {
    static LOGGER: BrowserLogger = BrowserLogger;
    if log::set_logger(&LOGGER).is_ok() {
        log::set_max_level(LevelFilter::Info);
        #[cfg(target_arch = "wasm32")]
        std::panic::set_hook(Box::new(|info| {
            web_sys::console::error_1(&format!("fgbudget {info}").into());
            crate::rum::report(&crate::report::Report::panic(info));
        }));
    }
}
