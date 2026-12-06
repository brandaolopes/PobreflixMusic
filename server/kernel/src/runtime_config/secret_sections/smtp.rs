//! SMTP connection for outgoing email (download-completed notifications).

use super::*;
use crate::runtime_config::sections::{check_range, Section};

/// SMTP connection used to send download-completed notification emails.
/// All fields except `enabled` and `from_*` are optional: an unconfigured
/// section means notifications are simply never sent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default, ToSchema)]
#[serde(default)]
pub struct SmtpSettings {
    /// Master switch: while off, no notification email is ever sent.
    pub enabled: bool,
    /// SMTP host, e.g. `smtp.example.com` or `localhost`.
    pub host: String,
    /// SMTP port. `587` for STARTTLS, `465` for implicit TLS, `25` plain.
    #[schema(minimum = 1, maximum = 65535)]
    pub port: i64,
    /// Use STARTTLS (port 587) or implicit TLS (port 465). Plain port 25
    /// when neither is set.
    pub tls: bool,
    /// SMTP username. Empty means no AUTH.
    pub username: String,
    /// SMTP password (encrypted at rest). Empty means no AUTH.
    #[serde(default)]
    #[schema(value_type = String)]
    pub password: Secret,
    /// From address shown to recipients, e.g. `droppedneedle@example.com`.
    pub from_email: String,
    /// From name shown to recipients, optional.
    pub from_name: String,
    /// Public base URL of this DroppedNeedle instance, used to build the
    /// "listen to the album" button. Empty means a relative link.
    pub base_url: String,
}

impl Section for SmtpSettings {
    const KEY: &'static str = "smtp";

    fn validate(&self) -> Result<(), ConfigError> {
        let key = Self::KEY;
        if !self.host.is_empty() {
            check_range(key, "port", self.port, 1, 65535)?;
        }
        if !self.from_email.is_empty() && !self.from_email.contains('@') {
            return Err(ConfigError::Validation {
                section: key,
                field: "from_email",
                reason: "must be a valid email address".to_owned(),
            });
        }
        Ok(())
    }
}

impl SecretSection for SmtpSettings {
    fn secret_fields(&mut self) -> Vec<SecretField<'_>> {
        vec![SecretField {
            value: &mut self.password,
            strip: false,
        }]
    }
}
