use axum::extract::{FromRequestParts, RawPathParams};
use axum::http::request::Parts;
use fgbudget_actual_math::Month;
use fgbudget_wire_meta::ApiError;

const API_KEY_PARAM: &str = "api_key";

/// The `{api_key}` path segment: an API key's id, a positive integer. Never the key itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApiKeyId(pub i64);

impl<S: Send + Sync> FromRequestParts<S> for ApiKeyId {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let unparsable = || ApiError::unparsable_id("API key id must be an integer");
        let params = RawPathParams::from_request_parts(parts, state)
            .await
            .map_err(|_| unparsable())?;
        let segment = params.iter().find(|(name, _)| *name == API_KEY_PARAM);
        match segment.map(|(_, value)| value.parse::<i64>()) {
            Some(Ok(id)) if id > 0 => Ok(Self(id)),
            Some(Ok(_)) => Err(ApiError::invalid_id("API key id must be positive")),
            _ => Err(unparsable()),
        }
    }
}

const ENTITY_PARAM: &str = "id";
const CATEGORY_PARAM: &str = "category_id";
const MONTH_PARAM: &str = "month";
use fgbudget_utils::MAX_ROW_ID_CHARS as MAX_ENTITY_ID_CHARS;
const EXTERNAL_PARAM: &str = "external_id";
// The bridge's own bound on an account id.
const MAX_EXTERNAL_ID_CHARS: usize = 256;

// A budget's ids are its clients' strings: anything short and printable may be one.
async fn segment<S: Send + Sync>(
    parts: &mut Parts,
    state: &S,
    name: &str,
    max_chars: usize,
) -> Result<String, ApiError> {
    let unparsable = || ApiError::unparsable_id("The id in the path is not one");
    let params = RawPathParams::from_request_parts(parts, state)
        .await
        .map_err(|_| unparsable())?;
    let value = params.iter().find(|(param, _)| *param == name);
    let value = value.map(|(_, value)| value).ok_or_else(unparsable)?;
    let is_id = !value.is_empty()
        && value.chars().count() <= max_chars
        && !value.chars().any(char::is_control);
    if is_id {
        Ok(value.to_owned())
    } else {
        Err(ApiError::invalid_id(
            "The id in the path is too long or not printable",
        ))
    }
}

/// The `{id}` path segment: the id of a row of the budget, as its clients made it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntityId(pub String);

impl<S: Send + Sync> FromRequestParts<S> for EntityId {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        Ok(Self(
            segment(parts, state, ENTITY_PARAM, MAX_ENTITY_ID_CHARS).await?,
        ))
    }
}

/// The `{category_id}` path segment of a month's category.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CategoryId(pub String);

impl<S: Send + Sync> FromRequestParts<S> for CategoryId {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        Ok(Self(
            segment(parts, state, CATEGORY_PARAM, MAX_ENTITY_ID_CHARS).await?,
        ))
    }
}

/// The `{month}` path segment: `YYYY-MM`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonthSegment(pub Month);

impl<S: Send + Sync> FromRequestParts<S> for MonthSegment {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let text = segment(parts, state, MONTH_PARAM, MAX_ENTITY_ID_CHARS).await?;
        let month = text.parse::<Month>();
        month
            .map(Self)
            .map_err(|_| ApiError::unparsable_id("A month is written YYYY-MM"))
    }
}

/// The `{external_id}` path segment: a bank's own id for one of its accounts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExternalAccountId(pub String);

impl<S: Send + Sync> FromRequestParts<S> for ExternalAccountId {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let id = segment(parts, state, EXTERNAL_PARAM, MAX_EXTERNAL_ID_CHARS).await?;
        Ok(Self(id))
    }
}

const NOTICE_PARAM: &str = "notice";

/// The `{notice}` path segment: a notice's id, a positive integer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoticeId(pub i64);

impl<S: Send + Sync> FromRequestParts<S> for NoticeId {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let unparsable = || ApiError::unparsable_id("Notice id must be an integer");
        let params = RawPathParams::from_request_parts(parts, state)
            .await
            .map_err(|_| unparsable())?;
        let segment = params.iter().find(|(name, _)| *name == NOTICE_PARAM);
        match segment.map(|(_, value)| value.parse::<i64>()) {
            Some(Ok(id)) if id > 0 => Ok(Self(id)),
            Some(Ok(_)) => Err(ApiError::invalid_id("Notice id must be positive")),
            _ => Err(unparsable()),
        }
    }
}

const INDEX_PARAM: &str = "index";
// A message keeps at most a few dozen files; anything larger is no index of one.
const MAX_INDEX: u32 = 1000;

/// The `{index}` path segment: a file's place among a message's attachments, from 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AttachmentIndex(pub u32);

impl<S: Send + Sync> FromRequestParts<S> for AttachmentIndex {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let unparsable = || ApiError::unparsable_id("An attachment index is a number");
        let params = RawPathParams::from_request_parts(parts, state)
            .await
            .map_err(|_| unparsable())?;
        let segment = params.iter().find(|(name, _)| *name == INDEX_PARAM);
        match segment.map(|(_, value)| value.parse::<u32>()) {
            Some(Ok(index)) if index < MAX_INDEX => Ok(Self(index)),
            Some(Ok(_)) => Err(ApiError::invalid_id("No message has that many attachments")),
            _ => Err(unparsable()),
        }
    }
}
