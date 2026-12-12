use fgbudget_config::Locale;
use fgbudget_extractors::ReadBudget;
use fgbudget_wire::LocaleData;
use fgbudget_wire_meta::{ApiError, ResponseData};

pub(crate) fn locale_data(locale: &Locale) -> LocaleData {
    LocaleData {
        currency: locale.currency.clone(),
        currency_symbol: locale.currency_symbol.clone(),
        decimal_places: locale.decimal_places,
        number_format: locale.number_format.as_str().to_owned(),
        first_day_of_week: locale.first_day_of_week,
        date_format: locale.date_format.clone(),
        hide_fraction: locale.hide_fraction,
    }
}

/// How money and dates read in the budget: the number and date format, the week's first day
/// and whether fractions show come from its own preferences when it has them.
pub async fn handle(budget: &mut ReadBudget<'_>) -> Result<ResponseData<LocaleData>, ApiError> {
    Ok(ResponseData::from_data(locale_data(
        &*budget.locale().await?,
    )))
}
