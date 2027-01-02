//! The `domain_user` record API: the row that holds the user's learning data.
//!
//! Probed on TrailBase v0.35.10 (task origa#3165, slice 0): `PATCH` ignores
//! `If-Unmodified-Since`, and `updated_at` is stored verbatim from the
//! request body. So the caller compares `updated_at` itself and writes a
//! fresh stamp on every update, otherwise the client's delta probe never
//! sees the change.

use super::{TrailBase, TrailBaseError};
use origa::domain::{OrigaError, User};
use origa::domain::{UserRow, user_to_json};
use serde_json::Value;

/// A fetched row: the record id plus the decoded user.
#[derive(Clone, Debug)]
pub struct UserRecord {
    pub record_id: i64,
    /// The stamp as TrailBase stores it; the update compares against it.
    pub updated_at: String,
    pub user: User,
}

#[derive(Debug, thiserror::Error)]
pub enum RecordError {
    #[error(transparent)]
    Upstream(#[from] TrailBaseError),
    #[error("TrailBase answered {status}: {body}")]
    Unauthorized { status: u16, body: String },
    #[error("the user row is not valid: {0}")]
    Row(String),
    #[error("the user row changed during the update, retry")]
    Conflict,
}

const TABLE: &str = "domain_user";

pub struct Records<'a> {
    trailbase: &'a TrailBase,
    auth_token: &'a str,
}

impl<'a> Records<'a> {
    pub fn new(trailbase: &'a TrailBase, auth_token: &'a str) -> Self {
        Self {
            trailbase,
            auth_token,
        }
    }

    /// Fetches the user's row. `trailbase_id` is the JWT `sub` verbatim.
    pub async fn fetch(&self, trailbase_id: &str) -> Result<Option<UserRecord>, RecordError> {
        let url = format!(
            "{}/api/records/v1/{TABLE}?filter[trailbase_id][$eq]={}&limit=1",
            self.trailbase.base_url(),
            encode(trailbase_id)
        );
        let body = self.get(&url).await?;
        // The list endpoint answers `{ "records": [...] }`, not a bare array
        // (seen on TrailBase v0.35.10).
        #[derive(serde::Deserialize)]
        struct Page {
            #[serde(default)]
            records: Vec<Value>,
        }
        let page: Page =
            serde_json::from_str(&body).map_err(|e| RecordError::Row(e.to_string()))?;
        page.records
            .into_iter()
            .next()
            .map(|row| self.to_record(row))
            .transpose()
    }

    /// Creates the learning row of a user who has none yet (an account born
    /// inside the chat connection); TrailBase assigns the id.
    pub async fn create(&self, user: &User, trailbase_id: &str) -> Result<(), RecordError> {
        let body = user_to_json(user, trailbase_id).map_err(row_error)?;
        self.send(
            self.trailbase
                .http()
                .post(format!(
                    "{}/api/records/v1/{TABLE}",
                    self.trailbase.base_url()
                ))
                .bearer_auth(self.auth_token)
                .json(&body),
        )
        .await?;
        Ok(())
    }

    /// Partial update of the stored columns; `updated_at` gets a fresh stamp.
    pub async fn update(
        &self,
        record_id: i64,
        user: &User,
        trailbase_id: &str,
    ) -> Result<String, RecordError> {
        let body = user_to_json(user, trailbase_id).map_err(row_error)?;
        let stamp = body["updated_at"]
            .as_str()
            .ok_or_else(|| RecordError::Row("updated_at missing from the wire body".to_string()))?
            .to_string();
        self.patch(
            &format!(
                "{}/api/records/v1/{TABLE}/{record_id}",
                self.trailbase.base_url()
            ),
            &body,
        )
        .await?;
        Ok(stamp)
    }

    async fn get(&self, url: &str) -> Result<String, RecordError> {
        self.send(self.trailbase.http().get(url).bearer_auth(self.auth_token))
            .await
    }

    async fn patch(&self, url: &str, body: &Value) -> Result<(), RecordError> {
        self.send(
            self.trailbase
                .http()
                .patch(url)
                .bearer_auth(self.auth_token)
                .json(body),
        )
        .await
        .map(|_| ())
    }

    async fn send(&self, request: reqwest::RequestBuilder) -> Result<String, RecordError> {
        let response = request
            .send()
            .await
            .map_err(|e| TrailBaseError::Transport(crate::errors::error_chain(&e)))?;
        let status = response.status().as_u16();
        let text = response
            .text()
            .await
            .map_err(|e| TrailBaseError::Transport(crate::errors::error_chain(&e)))?;
        if (200..300).contains(&status) {
            return Ok(text);
        }
        let cut: String = text.chars().take(300).collect();
        if status == 401 || status == 403 {
            return Err(RecordError::Unauthorized { status, body: cut });
        }
        Err(RecordError::Upstream(TrailBaseError::Status {
            status,
            body: cut,
        }))
    }

    fn to_record(&self, row: Value) -> Result<UserRecord, RecordError> {
        let record_id = row
            .get("id")
            .and_then(Value::as_i64)
            .ok_or_else(|| RecordError::Row("record id missing".to_string()))?;
        let parsed: UserRow =
            serde_json::from_value(row).map_err(|e| RecordError::Row(e.to_string()))?;
        let updated_at = parsed.updated_at().to_rfc3339();
        Ok(UserRecord {
            record_id,
            updated_at,
            user: parsed.to_user(),
        })
    }
}

fn row_error(e: OrigaError) -> RecordError {
    RecordError::Row(e.to_string())
}

/// Percent-encoding for a query value: the JWT `sub` carries `=` padding.
fn encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char)
            },
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_value_encoding_covers_the_padding_of_sub() {
        assert_eq!(
            encode("A2rIWFcSTym4bqxjoG0H2Q=="),
            "A2rIWFcSTym4bqxjoG0H2Q%3D%3D"
        );
    }
}
