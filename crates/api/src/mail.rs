//! Envoi d'e-mails. En développement, les e-mails sont écrits dans les logs ;
//! le fournisseur réel (SMTP ou API) se branchera derrière ce même trait.

use std::sync::Arc;

pub trait Mailer: Send + Sync {
    fn send<'a>(
        &'a self,
        to: &'a str,
        subject: &'a str,
        body: &'a str,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = anyhow::Result<()>> + Send + 'a>>;
}

pub struct LogMailer;

impl Mailer for LogMailer {
    fn send<'a>(
        &'a self,
        to: &'a str,
        subject: &'a str,
        body: &'a str,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = anyhow::Result<()>> + Send + 'a>> {
        Box::pin(async move {
            tracing::info!(%to, %subject, "e-mail (dev) :\n{body}");
            Ok(())
        })
    }
}

pub type SharedMailer = Arc<dyn Mailer>;
