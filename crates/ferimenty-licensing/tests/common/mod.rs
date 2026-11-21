//! Fixtures compartidos por las pruebas. TODAS las claves son de PRUEBA, derivadas de una etiqueta
//! publica: NO son secretas y NUNCA deben usarse fuera de pruebas.
#![allow(dead_code)]

use ed25519_dalek::SigningKey;
use ferimenty_licensing::keys::{KeyDesc, KeySetDoc, KeySetStatus, ROOT_KID, TrustStore};
use ferimenty_licensing::license::{Lease, LeaseSource, License};
use ferimenty_licensing::possession::device_id;
use ferimenty_licensing::ticket::{Reserva, Ticket};
use ferimenty_licensing::types::{Effort, Mode, Plan, ReserveSource, SubjectKind, TicketKind};
use sha2::{Digest, Sha256};

/// 2026-11-20T12:00:00Z
pub const T0: i64 = 1_795_132_800 + 12 * 3600;
pub const DAY: i64 = 86_400;

pub fn test_sk(label: &str) -> SigningKey {
    let seed: [u8; 32] = Sha256::digest(format!("FERIMENTY TEST ONLY KEY :: {label}")).into();
    SigningKey::from_bytes(&seed)
}

pub fn seed_hex(label: &str) -> String {
    hex::encode(Sha256::digest(format!(
        "FERIMENTY TEST ONLY KEY :: {label}"
    )))
}

pub fn pk_hex(label: &str) -> String {
    hex::encode(test_sk(label).verifying_key().as_bytes())
}

pub fn did(label: &str) -> String {
    device_id(&test_sk(label).verifying_key())
}

pub fn sha(s: &str) -> String {
    hex::encode(Sha256::digest(s.as_bytes()))
}

/// Conjunto de claves de servicio de prueba (serial 7).
pub fn keyset_doc() -> KeySetDoc {
    let d = |kid: &str, status, until| KeyDesc {
        kid: kid.into(),
        pk: pk_hex(kid),
        status,
        verify_until: until,
    };
    KeySetDoc::new(
        7,
        T0 - DAY,
        vec![
            d("svc-2026-10", KeySetStatus::Retiring, Some(T0 + 30 * DAY)),
            d("svc-2026-11", KeySetStatus::Active, None),
            d("svc-leaked", KeySetStatus::Revoked, None),
        ],
    )
}

pub fn keyset_token() -> String {
    ferimenty_licensing::keys::seal_keyset(&keyset_doc(), &test_sk(ROOT_KID)).unwrap()
}

pub fn trust() -> TrustStore {
    let mut t = TrustStore::root_only(test_sk(ROOT_KID).verifying_key());
    t.apply_keyset(&keyset_token(), &test_sk(ROOT_KID).verifying_key(), T0)
        .unwrap();
    t
}

pub fn free_license(kid: &str, iat: i64) -> License {
    License {
        ver: 1,
        iss: "ferimenty-cloud".into(),
        sub: "inst-3f9a1c0e5b7d4a28".into(),
        sub_tipo: SubjectKind::Instalacion,
        jti: "lic-free-0001".into(),
        kid: kid.into(),
        cnf: did("device-A"),
        plan: Plan::Gratis,
        esfuerzo_max: Effort::Medium,
        premium_hasta: None,
        tope_dia: Some(4),
        regen_por_video: Some(6),
        zona: "America/Mexico_City".into(),
        iat,
        exp: iat + 48 * 3600,
        bundle_min: 1,
        rev_epoch: 0,
        min_version: "0.1.0".into(),
        lease: None,
    }
}

/// Premium con suscripcion hasta `hasta`; `exp = min(hasta + 3 d, iat + 35 d)`.
pub fn premium_license(kid: &str, iat: i64, hasta: i64) -> License {
    let exp = (hasta + 3 * DAY).min(iat + 35 * DAY);
    License {
        sub: "acct-7d21b9c4e0a35f68".into(),
        sub_tipo: SubjectKind::Cuenta,
        jti: "lic-prem-0001".into(),
        plan: Plan::Premium,
        esfuerzo_max: Effort::High,
        premium_hasta: Some(hasta),
        tope_dia: None,
        regen_por_video: None,
        exp,
        lease: Some(Lease {
            fuente: LeaseSource::Suscripcion,
            fuente_hasta: hasta,
            gracia_dias: 3,
            generacion_offline: true,
            adaptable: false,
            bundle_max: 3,
            llave_sellada_sha256: sha("test-wrapped-content-key"),
            cnf_cifrado: sha("test-x25519-public-key"),
        }),
        ..free_license(kid, iat)
    }
}

pub fn ticket(kid: &str, emitido: i64) -> Ticket {
    Ticket {
        ver: 1,
        iss: "ferimenty-cloud".into(),
        kid: kid.into(),
        tid: "tkt-0001".into(),
        sub: "inst-3f9a1c0e5b7d4a28".into(),
        sub_tipo: SubjectKind::Instalacion,
        did: did("device-A"),
        tipo: TicketKind::Video,
        esfuerzo: Effort::Medium,
        modo: Mode::Local,
        proyecto_ref: sha("project-1"),
        parent_tid: None,
        nonce: "00112233445566778899aabbccddeeff".into(),
        idx_ledger: 1,
        emitido,
        activar_hasta: emitido + 900,
        min_version: "0.1.0".into(),
        rev_epoch: 0,
        reserva: Reserva {
            fuente: ReserveSource::Dia,
            periodo: "2026-11-20".into(),
            cantidad: 1,
            grant_id: None,
        },
    }
}
