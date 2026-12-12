//! What every screen must hold at any width: nothing overflows sideways, no control leaves
//! the viewport, a group's name is never cut short for the badge beside it, and on a wide
//! screen the page fills its content area or sits centered in it. A journey may also ask that
//! a table's rows keep to one line and one height.
use crate::{App, Outcome, ensure};

/// The page's sideways overflow, every visible control that leaves the viewport (except in a
/// row made to scroll sideways, the phone's filter chips) and every clipped group name.
const BOUNDS: &str = "(() => { const scrolls = e => { for (let p = e.parentElement; p; p = p.parentElement) { if (['auto', 'scroll'].includes(getComputedStyle(p).overflowX)) return true; } return false; }; const outside = [...document.querySelectorAll('a,button,input,select')].filter(e => { const r = e.getBoundingClientRect(); return r.width > 0 && (r.left < -1 || r.right > visualViewport.width + 1) && !scrolls(e); }).map(e => e.textContent.trim() || e.getAttribute('aria-label') || e.id || `${e.tagName}.${e.className}`); const cut = [...document.querySelectorAll('.tg .name')].filter(e => e.scrollWidth > e.clientWidth + 1).map(e => e.textContent.trim()); const main = document.querySelector('main#content'); let dead = 0; if (main && visualViewport.width >= 900) { const m = main.getBoundingClientRect(); const kids = [...main.children].filter(e => getComputedStyle(e).position !== 'fixed').map(e => e.getBoundingClientRect()).filter(r => r.width > 0 && r.height > 0); if (kids.length) { const right = m.right - Math.max(...kids.map(r => r.right)); const left = Math.min(...kids.map(r => r.left)) - m.left; dead = Math.abs(right - left) <= 8 ? 0 : right - left; } } return { overflow: document.documentElement.scrollWidth - visualViewport.width, outside, cut, dead }; })()";

/// For the rows a selector matches: how many, their distinct heights and every cell whose text
/// takes more than one line. Applied to the selector as `(ROWS)("selector")`.
const ROWS: &str = "(selector => { const rows = [...document.querySelectorAll(selector)]; const lines = c => { const s = getComputedStyle(c); const line = parseFloat(s.lineHeight) || parseFloat(s.fontSize) * 1.35; return Math.round(c.getBoundingClientRect().height / line); }; return { width: innerWidth, count: rows.length, heights: [...new Set(rows.map(r => Math.round(r.getBoundingClientRect().height)))], wrapped: rows.flatMap(r => [...r.children].filter(c => lines(c) > 1).map(c => c.textContent.trim())) }; })";

impl App {
    /// The rows `selector` matches share one height and no cell wraps. A row's minimum height
    /// hides a cell on two lines, so the cells are measured as well as the rows.
    pub async fn one_line_rows(&self, selector: &str) -> Outcome {
        let script = format!("({ROWS})({})", serde_json::json!(selector));
        let rows = self.page().evaluate(&script).await?;
        let label = format!("{selector} at {}px", rows["width"]);
        ensure(
            rows["count"].as_u64().is_some_and(|count| count > 1),
            &format!("{label}: fewer than two rows to measure"),
        )?;
        ensure(
            rows["wrapped"].as_array().is_some_and(Vec::is_empty),
            &format!("{label}: cells on more than one line: {}", rows["wrapped"]),
        )?;
        ensure(
            rows["heights"].as_array().is_some_and(|h| h.len() == 1),
            &format!("{label}: rows of different heights: {}", rows["heights"]),
        )
    }

    /// Takes the step's picture and checks the screen's bounds.
    pub async fn fits(&self, step: &str) -> Outcome {
        self.screenshot(step).await?;
        let bounds = self.page().evaluate(BOUNDS).await?;
        let label = format!("{step} at {}px", self.viewport.width);
        ensure(
            bounds["overflow"]
                .as_f64()
                .is_some_and(|overflow| overflow <= 1.0),
            &format!("{label}: overflows by {}px", bounds["overflow"]),
        )?;
        ensure(
            bounds["outside"].as_array().is_some_and(Vec::is_empty),
            &format!("{label}: controls outside: {}", bounds["outside"]),
        )?;
        // On a wide screen the content fills its area or is centered in it: no dead right side.
        ensure(
            bounds["dead"].as_f64().is_some_and(|dead| dead <= 8.0),
            &format!(
                "{label}: {}px of the content area is left empty on the right",
                bounds["dead"]
            ),
        )?;
        ensure(
            bounds["cut"].as_array().is_some_and(Vec::is_empty),
            &format!("{label}: group names cut short: {}", bounds["cut"]),
        )
    }

    /// The trimmed text of the first match, or nothing.
    pub async fn text_of(&self, selector: &str) -> Outcome<String> {
        self.page()
            .text(&format!(
                "document.querySelector({})?.textContent.trim() ?? ''",
                serde_json::json!(selector)
            ))
            .await
    }

    /// Picks the option of a select by the text it shows.
    pub async fn choose_named(&self, selector: &str, label: &str) -> Outcome {
        let (selector, label) = (serde_json::json!(selector), serde_json::json!(label));
        let script = format!(
            "(() => {{ const e = document.querySelector({selector}); const o = e && [...e.options].find(o => o.textContent.trim() === {label}); if (!o) return false; e.value = o.value; e.dispatchEvent(new Event('change', {{ bubbles: true }})); return true; }})()"
        );
        self.page()
            .wait(&script, &format!("choose {label} in {selector}"))
            .await
    }
}

impl App {
    /// Picks from a searchable picker as a person does: opens the field, types `typed`, and
    /// takes the option named `label` (with Enter when it is the best match, else by a press).
    pub async fn pick(&self, selector: &str, typed: &str, label: &str) -> Outcome {
        self.pick_as(selector, typed, label, false).await
    }

    /// The same on a picker that acts at once and keeps no value, as a selection bar's does.
    pub async fn pick_to_act(&self, selector: &str, typed: &str, label: &str) -> Outcome {
        self.pick_as(selector, typed, label, true).await
    }

    async fn pick_as(&self, selector: &str, typed: &str, label: &str, is_action: bool) -> Outcome {
        let page = self.page();
        let (field, wanted) = (serde_json::json!(selector), serde_json::json!(label));
        page.click(selector).await?;
        let search = format!("{selector}-search");
        page.wait(
            &format!(
                "document.activeElement === document.querySelector({})",
                serde_json::json!(search)
            ),
            &format!("the search of {selector} has the keyboard"),
        )
        .await?;
        page.edit(&search, typed).await?;
        let script = format!(
            "(() => {{ const options = [...document.querySelectorAll('.pk [role=option]')]; const named = o => o.querySelector('.trunc').textContent.trim() === {wanted}; const o = options.find(named); if (!o) return false; if (o.classList.contains('on')) document.querySelector({}).dispatchEvent(new KeyboardEvent('keydown', {{ key: 'Enter', bubbles: true, cancelable: true }})); else o.click(); return true; }})()",
            serde_json::json!(search)
        );
        page.wait(&script, &format!("pick {label} in {selector}"))
            .await?;
        if is_action {
            return page
                .wait("!document.querySelector('.pk')", "the picker closes")
                .await;
        }
        page.wait(
            &format!("!document.querySelector('.pk') && document.querySelector({field})?.textContent.trim() === {wanted}"),
            &format!("{selector} shows {label}"),
        )
        .await
    }
}
