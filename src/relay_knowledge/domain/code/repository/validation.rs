use super::super::{DomainError, error::required_text};

const MAX_QUALIFIER_VALUES: usize = 256;
const MAX_QUALIFIER_BYTES: usize = 16_384;

pub(super) fn check_qualifier_budget(
    field: &'static str,
    values: &[String],
) -> Result<(), DomainError> {
    if values.len() > MAX_QUALIFIER_VALUES
        || values.iter().map(String::len).sum::<usize>() > MAX_QUALIFIER_BYTES
    {
        let message = if field == "language_filter" {
            "language filter budget exceeded"
        } else {
            "query filter budget exceeded"
        };
        return Err(DomainError::invalid(field, message));
    }
    Ok(())
}

pub(crate) fn deserialize_language_filters<'de, D>(deserializer: D) -> Result<Vec<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let values = <Vec<String> as serde::Deserialize>::deserialize(deserializer)?;
    normalize_filter_list("language_filter", values).map_err(serde::de::Error::custom)
}

pub(crate) fn normalize_filter_list(
    field: &'static str,
    values: Vec<String>,
) -> Result<Vec<String>, DomainError> {
    if field == "language_filter" {
        check_qualifier_budget(field, &values)?;
    }
    let mut normalized = Vec::new();
    for value in values {
        let value = required_text(field, value)?;
        if field == "language_filter"
            && (value.starts_with("__relay_") || value.contains([',', ';']))
        {
            return Err(DomainError::invalid(
                field,
                "internal language constraints are not request parameters",
            ));
        }
        if !normalized.contains(&value) {
            normalized.push(value);
        }
    }

    Ok(normalized)
}

pub(super) fn checked_u32(field: &'static str, value: usize) -> Result<u32, DomainError> {
    u32::try_from(value).map_err(|_| DomainError::invalid(field, "must fit in u32"))
}
