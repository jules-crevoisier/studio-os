//! Paiement en ligne par Stripe Checkout : vérification de la signature des
//! webhooks et préparation des paramètres de session. Aucun appel réseau ici.

use sha2::{Digest, Sha256};

/// Écart toléré entre l'horodatage signé et l'heure du serveur (secondes).
pub const TOLERANCE_SECS: i64 = 300;

fn hmac_sha256(key: &[u8], msg: &[u8]) -> [u8; 32] {
    const B: usize = 64;
    let mut k = [0u8; B];
    if key.len() > B {
        k[..32].copy_from_slice(&Sha256::digest(key));
    } else {
        k[..key.len()].copy_from_slice(key);
    }
    let mut ipad = [0x36u8; B];
    let mut opad = [0x5cu8; B];
    for i in 0..B {
        ipad[i] ^= k[i];
        opad[i] ^= k[i];
    }
    let mut inner = Sha256::new();
    inner.update(ipad);
    inner.update(msg);
    let inner = inner.finalize();
    let mut outer = Sha256::new();
    outer.update(opad);
    outer.update(inner);
    let mut out = [0u8; 32];
    out.copy_from_slice(&outer.finalize());
    out
}

fn eq_ct(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Signature `v1` attendue pour un corps et un horodatage donnés.
pub fn sign(secret: &str, timestamp: i64, payload: &[u8]) -> String {
    let mut msg = format!("{timestamp}.").into_bytes();
    msg.extend_from_slice(payload);
    hex::encode(hmac_sha256(secret.as_bytes(), &msg))
}

#[derive(Debug, PartialEq, Eq)]
pub enum SignatureError {
    Malformed,
    Expired,
    Mismatch,
}

/// Vérifie l'en-tête `Stripe-Signature` (`t=…,v1=…[,v1=…]`). Les autres
/// entrées (`v0`, informations de débogage) sont ignorées.
pub fn verify(header: &str, payload: &[u8], secret: &str, now: i64) -> Result<(), SignatureError> {
    let mut t: Option<i64> = None;
    let mut sigs = Vec::new();
    for part in header.split(',') {
        let Some((k, v)) = part.trim().split_once('=') else { continue };
        match k {
            "t" => t = v.parse().ok(),
            "v1" => sigs.push(v.to_string()),
            _ => {}
        }
    }
    let t = t.ok_or(SignatureError::Malformed)?;
    if sigs.is_empty() {
        return Err(SignatureError::Malformed);
    }
    if (now - t).abs() > TOLERANCE_SECS {
        return Err(SignatureError::Expired);
    }
    let expected = sign(secret, t, payload);
    if sigs.iter().any(|s| eq_ct(s.as_bytes(), expected.as_bytes())) {
        Ok(())
    } else {
        Err(SignatureError::Mismatch)
    }
}

/// Clé secrète plausible (`sk_test_…`, `sk_live_…` ou clé restreinte `rk_…`).
pub fn valid_secret_key(k: &str) -> bool {
    (k.starts_with("sk_test_") || k.starts_with("sk_live_") || k.starts_with("rk_test_") || k.starts_with("rk_live_"))
        && k.len() >= 20
        && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

pub fn valid_webhook_secret(k: &str) -> bool {
    k.starts_with("whsec_") && k.len() >= 20 && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// Version masquée d'une clé, pour l'affichage (`sk_live_…a1b2`).
pub fn key_hint(k: &str) -> String {
    let prefix: String = k.split('_').take(2).collect::<Vec<_>>().join("_");
    let tail: String = k.chars().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect();
    format!("{prefix}_…{tail}")
}

pub struct CheckoutParams<'a> {
    pub invoice_id: &'a str,
    pub studio_id: &'a str,
    pub label: &'a str,
    pub amount: i64,
    pub currency: &'a str,
    pub customer_email: Option<&'a str>,
    pub success_url: &'a str,
    pub cancel_url: &'a str,
}

/// Paramètres `application/x-www-form-urlencoded` de `POST /v1/checkout/sessions`.
pub fn checkout_form(p: &CheckoutParams) -> Vec<(String, String)> {
    let mut f: Vec<(String, String)> = vec![
        ("mode".into(), "payment".into()),
        ("success_url".into(), p.success_url.into()),
        ("cancel_url".into(), p.cancel_url.into()),
        ("client_reference_id".into(), p.invoice_id.into()),
        ("line_items[0][quantity]".into(), "1".into()),
        ("line_items[0][price_data][currency]".into(), p.currency.to_ascii_lowercase()),
        ("line_items[0][price_data][unit_amount]".into(), p.amount.to_string()),
        ("line_items[0][price_data][product_data][name]".into(), p.label.into()),
        ("metadata[invoice_id]".into(), p.invoice_id.into()),
        ("metadata[studio_id]".into(), p.studio_id.into()),
        ("payment_intent_data[metadata][invoice_id]".into(), p.invoice_id.into()),
    ];
    if let Some(e) = p.customer_email.filter(|e| e.contains('@')) {
        f.push(("customer_email".into(), e.into()));
    }
    f
}

/// Encodage formulaire (RFC 3986 non réservés conservés, espace en `+`).
pub fn form_encode(pairs: &[(String, String)]) -> String {
    let enc = |s: &str| {
        let mut o = String::new();
        for b in s.bytes() {
            match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => o.push(b as char),
                b' ' => o.push('+'),
                _ => o.push_str(&format!("%{b:02X}")),
            }
        }
        o
    };
    pairs.iter().map(|(k, v)| format!("{}={}", enc(k), enc(v))).collect::<Vec<_>>().join("&")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hmac_vecteur_rfc4231() {
        // RFC 4231, cas 2.
        let mac = hmac_sha256(b"Jefe", b"what do ya want for nothing?");
        assert_eq!(hex::encode(mac), "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843");
    }

    #[test]
    fn signature_webhook() {
        let body = br#"{"id":"evt_1","type":"checkout.session.completed"}"#;
        let secret = "whsec_test_abcdefghijklmnop";
        let sig = sign(secret, 1_800_000_000, body);
        let header = format!("t=1800000000,v0=deadbeef,v1={sig},secret=whsec_…");
        assert_eq!(verify(&header, body, secret, 1_800_000_100), Ok(()));
        assert_eq!(verify(&header, body, secret, 1_800_001_000), Err(SignatureError::Expired));
        assert_eq!(verify(&header, b"{}", secret, 1_800_000_100), Err(SignatureError::Mismatch));
        assert_eq!(verify(&header, body, "whsec_autre_secret_xyz", 1_800_000_100), Err(SignatureError::Mismatch));
        assert_eq!(verify("v1=abc", body, secret, 0), Err(SignatureError::Malformed));
    }

    #[test]
    fn cles_et_formulaire() {
        assert!(valid_secret_key("sk_test_51AbcdEFghijkLMNOP"));
        assert!(!valid_secret_key("pk_test_51AbcdEFghijkLMNOP"));
        assert!(!valid_secret_key("sk_test_x"));
        assert!(valid_webhook_secret("whsec_1234567890abcdef"));
        assert_eq!(key_hint("sk_live_51AbcdEFghijkLMNOPa1b2"), "sk_live_…a1b2");
        let f = checkout_form(&CheckoutParams {
            invoice_id: "i", studio_id: "s", label: "Facture 2026-0001 · Studio", amount: 130000,
            currency: "EUR", customer_email: None, success_url: "https://x/i/t?paiement=ok", cancel_url: "https://x/i/t",
        });
        let body = form_encode(&f);
        assert!(body.contains("line_items%5B0%5D%5Bprice_data%5D%5Bunit_amount%5D=130000"));
        assert!(body.contains("currency%5D=eur"));
        assert!(body.contains("success_url=https%3A%2F%2Fx%2Fi%2Ft%3Fpaiement%3Dok"));
        assert!(body.contains("Facture+2026-0001+%C2%B7+Studio"));
    }
}
