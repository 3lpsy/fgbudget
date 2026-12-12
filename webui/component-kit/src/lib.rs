//! The design system's building blocks. Every page is assembled from these and the classes
//! of `app/assets/fg.css`, so a control looks and behaves the same wherever it is.

#![allow(non_snake_case)]
// Dioxus components are types in the RSX tree, so they are named like
// types. `non_snake_case` would fire on every one of them.

mod button;
mod figure;
mod form;
mod list_count;
mod list_end;
mod menu;
mod range_sheet;
mod section;
mod sheet;
mod state;
mod toolbar;

pub use button::{Button, ButtonKind, Chip, IconButton};
pub use figure::{Balance, ProgressBar, Tag, Tone};
pub use form::{
    AmountInput, DateInput, Field, Options, PickOption, Picker, Picks, Segmented, Select,
    TextInput, Toggle, options, picks, picks_after,
};
pub use list_count::ListCount;
pub use list_end::ListEnd;
pub use menu::{MenuItem, MoreMenu};
pub use range_sheet::RangeSheet;
pub use section::{ConfirmRow, Section, SectionError, SectionWaiting};
pub use sheet::{NumberPad, PadAmount, Sheet};
pub use state::{EmptyState, ErrorState, FormProblem, OffNote, Skeleton, Stale, ToastView};
pub use toolbar::Toolbar;
