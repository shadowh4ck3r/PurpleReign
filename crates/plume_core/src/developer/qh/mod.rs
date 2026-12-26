pub mod account;
pub mod app_groups;
pub mod app_ids;
pub mod certs;
pub mod devices;
pub mod profile;
pub mod teams;

use crate::developer::DeveloperSession;
use plist::Integer;
use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::Error;

/// Decodes a developer portal reply, naming the request and the field types on failure.
/// Values are left out because replies can carry private data.
pub(crate) fn parse_reply<T: DeserializeOwned>(
    what: &str,
    reply: plist::Dictionary,
) -> Result<T, Error> {
    let value = plist::Value::Dictionary(reply);
    plist::from_value(&value).map_err(|source| Error::PlistParse {
        context: format!("Apple's {what} reply [{}]", shape(&value)),
        source,
    })
}

fn shape(value: &plist::Value) -> String {
    use plist::Value as V;
    let kind = |v: &V| match v {
        V::Array(_) => "array",
        V::Dictionary(_) => "dict",
        V::Boolean(_) => "bool",
        V::Integer(_) => "int",
        V::String(_) => "string",
        V::Data(_) => "data",
        V::Date(_) => "date",
        _ => "other",
    };
    value
        .as_dictionary()
        .map(|d| {
            d.iter()
                .map(|(k, v)| format!("{k}:{}", kind(v)))
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default()
}

#[allow(dead_code)]
#[derive(Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct QHResponseMeta {
    pub creation_timestamp: String,
    pub user_string: Option<String>,
    pub result_string: Option<String>,
    pub result_code: Integer,
    pub http_code: Option<Integer>,
    pub user_locale: String,
    pub protocol_version: String,
    pub request_id: Option<String>,
    pub result_url: Option<String>,
    pub response_id: String,
    pub page_number: Option<Integer>,
    pub page_size: Option<Integer>,
    pub total_records: Option<Integer>,
}

impl QHResponseMeta {
    pub fn to_error(self, url: String) -> crate::Error {
        let message = self
            .user_string
            .or(self.result_string)
            .unwrap_or_else(|| "Unknown API error".to_string());

        crate::Error::DeveloperApi {
            url,
            result_code: self.result_code.as_signed().unwrap_or(0),
            http_code: self.http_code.and_then(|c| c.as_signed().map(|v| v as u16)),
            message,
        }
    }
}
