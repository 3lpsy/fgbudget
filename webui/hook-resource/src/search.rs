use dioxus::prelude::*;
use fgbudget_webui_provider_backend::sleep;

/// How long typing must pause before a search is asked for.
const SEARCH_WAIT_MS: u32 = 250;

/// A search box's input handler: each keystroke shows in `typed` at once, and `settle` gets
/// the text once typing pauses, so only the newest text is asked for.
pub fn use_debounced(mut typed: Signal<String>, settle: Callback<String>) -> Callback<String> {
    use_callback(move |text: String| {
        typed.set(text.clone());
        spawn(async move {
            sleep(SEARCH_WAIT_MS).await;
            if *typed.peek() == text {
                settle.call(text);
            }
        });
    })
}

/// A list's search box: `typed` is what the box shows, `search` the trimmed text the list was
/// last asked for, and `oninput` the box's handler.
#[derive(Clone, Copy)]
pub struct Search {
    pub typed: Signal<String>,
    pub search: Signal<String>,
    pub oninput: Callback<String>,
}

impl Search {
    /// Empties the box and asks for every row again.
    pub fn clear(mut self) {
        self.typed.set(String::new());
        if !self.search.peek().is_empty() {
            self.search.set(String::new());
        }
    }
}

pub fn use_search() -> Search {
    let typed = use_signal(String::new);
    let mut search = use_signal(String::new);
    // Only a changed search asks, and a new one starts the list again from its first step.
    let ask = use_callback(move |text: String| {
        let wanted = text.trim().to_owned();
        if *search.peek() != wanted {
            search.set(wanted);
        }
    });
    let oninput = use_debounced(typed, ask);
    Search {
        typed,
        search,
        oninput,
    }
}
