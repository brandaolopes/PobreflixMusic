//! Outgoing email for download-completed notifications.
//!
//! Reads the `smtp` settings section live, so an admin can turn email on or
//! off, change the host or credentials, without a restart. An unconfigured
//! section (empty host) means notifications are silently skipped.

use std::sync::Arc;

use crate::downloads::store::TaskRow;
use droppedneedle_kernel::runtime_config::{Live, Section};
use lettre::{
    message::{header, MultiPart, SinglePart},
    transport::smtp::authentication::Credentials,
    AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor,
};
use tracing::{error, info, warn};

/// SMTP client built lazily from the live settings. Rebuilt whenever the
/// section changes, so credential rotation takes effect at once.
#[derive(Clone)]
pub struct SmtpMailer {
    settings: Live<droppedneedle_kernel::runtime_config::secret_sections::SmtpSettings>,
}

impl SmtpMailer {
    /// New mailer over the `smtp` section handle.
    pub fn new(
        settings: Live<droppedneedle_kernel::runtime_config::secret_sections::SmtpSettings>,
    ) -> Self {
        Self { settings }
    }

    /// Whether the section reads and email is switched on.
    pub fn enabled(&self) -> bool {
        self.settings
            .read()
            .map(|s| s.enabled)
            .unwrap_or(false)
    }

    /// Send one download-completed notification to the task's owner.
    /// Fails silently: a bad SMTP config must never block the download flow.
    pub async fn send_download_completed(&self, task: &TaskRow, user_email: &str) {
        let Some(section) = self.settings.read() else {
            return;
        };
        if !section.enabled || section.host.trim().is_empty() {
            return;
        }
        if user_email.trim().is_empty() {
            warn!(task_id = %task.id, "download completed but owner has no email; skipping");
            return;
        }

        let builder = Message::builder()
            .from(
                format!(
                    "{} <{}>",
                    section.from_name.trim(),
                    section.from_email.trim()
                )
                .parse()
                .unwrap_or_else(|_| {
                    format!("DroppedNeedle <{}>", section.from_email.trim())
                        .parse()
                        .unwrap()
                }),
            )
            .to(user_email.parse().unwrap())
            .subject(format!(
                "Seu álbum foi importado: {}",
                task.album_title
            ));

        let builder = match builder {
            Ok(b) => b,
            Err(error) => {
                error!(task_id = %task.id, %error, "cannot build notification email");
                return;
            }
        };

        let html = download_completed_html(task, &section.from_name, &section.base_url);
        let email = match builder.multipart(
            MultiPart::alternative()
                .singlepart(
                    SinglePart::builder()
                        .header(header::ContentType::TEXT_PLAIN_UTF_8)
                        .body(download_completed_text(task)),
                )
                .singlepart(
                    SinglePart::builder()
                        .header(header::ContentType::TEXT_HTML_UTF_8)
                        .body(html),
                ),
        ) {
            Ok(e) => e,
            Err(error) => {
                error!(task_id = %task.id, %error, "cannot assemble notification email");
                return;
            }
        };

        let transport = match self.transport(&section) {
            Some(t) => t,
            None => return,
        };

        match transport.send(email).await {
            Ok(_) => info!(task_id = %task.id, to = %user_email, "download-completed email sent"),
            Err(error) => error!(task_id = %task.id, to = %user_email, %error, "failed to send download-completed email"),
        }
    }

    /// Build an async SMTP transport from the section, or `None` if it cannot
    /// be built (bad host/port/TLS combo).
    fn transport(
        &self,
        section: &droppedneedle_kernel::runtime_config::secret_sections::SmtpSettings,
    ) -> Option<AsyncSmtpTransport<Tokio1Executor>> {
        let host = section.host.trim();
        if host.is_empty() {
            return None;
        }

        let port = section.port;
        let tls = section.tls;

        let builder = AsyncSmtpTransport::<Tokio1Executor>::relay(host)
            .port(port as u16)
            .map_err(|error| {
                warn!(%host, %port, %error, "invalid SMTP relay; notifications disabled");
            })
            .ok()?;

        let builder = if tls {
            builder.smtp_utf8(true).transport_utf8(true)
        } else {
            builder
        };

        let builder = if !section.username.trim().is_empty() && !section.password.expose().is_empty() {
            builder.credentials(Credentials::new(
                section.username.trim().to_owned(),
                section.password.expose().to_owned(),
            ))
        } else {
            builder
        };

        Some(builder)
    }
}

/// Plain-text body for the notification.
fn download_completed_text(task: &TaskRow) -> String {
    format!(
        "Olá,\n\nO álbum \"{}\" (artista: {}) foi importado com sucesso para sua biblioteca.\n\nFonte: {}\n\nAproveite!\n\n— DroppedNeedle",
        task.album_title, task.artist_name, task.source
    )
}

/// HTML body with the app's visual palette (daisyUI dark theme tokens).
/// The cover is fetched from the MusicBrainz Cover Art Archive using the
/// release-group MBID already on the task; no server-side HTTP is needed.
fn download_completed_html(task: &TaskRow, from_name: &str, base_url: &str) -> String {
    let from_name = if from_name.trim().is_empty() {
        "DroppedNeedle"
    } else {
        from_name.trim()
    };
    let cover = if !task.release_group_mbid.trim().is_empty() {
        format!(
            r#"<img src="https://coverartarchive.org/release-group/{}/front" alt="Capa do álbum" style="display:block;width:160px;height:160px;object-fit:cover;border-radius:8px;margin:0 auto 12px;background:#192219;border:1px solid #4d604d;" onerror="this.style.display='none';" />"#,
            task.release_group_mbid
        )
    } else {
        String::new()
    };
    let album_url = if !base_url.trim().is_empty() {
        format!("{}/album/{}", base_url.trim_end_matches('/'), task.release_group_mbid)
    } else {
        format!("/album/{}", task.release_group_mbid)
    };
    let button = if !task.release_group_mbid.trim().is_empty() {
        format!(
            r#"<table role="presentation" width="100%" cellpadding="0" cellspacing="0" style="margin:24px 0;">
  <tr>
    <td align="center">
      <table role="presentation" cellpadding="0" cellspacing="0" style="background:#b8ef64;border-radius:8px;">
        <tr>
          <td align="center" style="padding:14px 28px;">
            <a href="{}" style="display:inline-block;color:#121a12;font-weight:700;font-size:16px;text-decoration:none;border-radius:8px;">Ouvir álbum no player</a>
          </td>
        </tr>
      </table>
    </td>
  </tr>
</table>"#,
            album_url
        )
    } else {
        String::new()
    };

    format!(
        r#"<!doctype html>
<html lang="pt-BR">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Seu álbum foi importado</title>
</head>
<body style="margin:0;padding:0;background:#090e0b;color:#f3f5ef;font-family:system-ui,-apple-system,Segoe UI,Roboto,Helvetica,Arial,sans-serif;line-height:1.5;">
<table role="presentation" width="100%" cellpadding="0" cellspacing="0" style="background:#090e0b;padding:24px 12px;">
  <tr>
    <td align="center">
      <table role="presentation" width="100%" cellpadding="0" cellspacing="0" style="max-width:600px;background:#121913;border:1px solid #4d604d;border-radius:12px;overflow:hidden;">
        <!-- Header -->
        <tr>
          <td align="center" style="background:#b8ef64;color:#121a12;padding:24px;">
            <h1 style="margin:0;font-size:22px;font-weight:700;letter-spacing:-0.02em;">{}</h1>
          </td>
        </tr>
        <!-- Body -->
        <tr>
          <td style="padding:24px;color:#bac9b8;">
            <p style="margin:0 0 16px;font-size:16px;">Olá,</p>
            <p style="margin:0 0 16px;font-size:16px;">
              O álbum <strong style="color:#f3f5ef;">"{}"</strong> do artista <strong style="color:#f3f5ef;">{}</strong> foi importado com sucesso para sua biblioteca.
            </p>
            {cover}
            <table role="presentation" width="100%" cellpadding="0" cellspacing="0" style="background:#192219;border:1px solid #4d604d;border-radius:8px;margin:20px 0;">
              <tr>
                <td style="padding:16px;border-bottom:1px solid #263128;color:#bac9b8;font-size:14px;text-transform:uppercase;letter-spacing:0.05em;">Detalhes</td>
              </tr>
              <tr>
                <td style="padding:12px 16px;color:#f3f5ef;font-size:15px;">
                  <span style="color:#627662;">Álbum:</span> {}<br>
                  <span style="color:#627662;">Artista:</span> {}<br>
                  <span style="color:#627662;">Status:</span> <span style="color:#5fd3a8;">Importado com sucesso</span>
                </td>
              </tr>
            </table>
            {button}
            <p style="margin:0;font-size:14px;color:#bac9b8;">
              O álbum já está disponível para reprodução. Aproveite!
            </p>
          </td>
        </tr>
        <!-- Footer -->
        <tr>
          <td align="center" style="padding:16px;border-top:1px solid #263128;color:#627662;font-size:12px;">
            {} — notificação automática de download concluído<br>
            Se não solicitou este álbum, ignore esta mensagem.
          </td>
        </tr>
      </table>
    </td>
  </tr>
</table>
</body>
</html>"#,
        from_name,
        task.album_title,
        task.artist_name,
        task.album_title,
        task.artist_name,
        button,
        from_name,
    )
}
