//! Vectores de prueba reutilizables (Codex, servidor Cloud, otros lenguajes).
//!
//! * `vectors_are_up_to_date`: regenera los vectores de forma determinista (Ed25519 es determinista y
//!   las claves de prueba salen de una etiqueta publica) y los compara con `tests/vectors/*.json`.
//!   Para reescribirlos: `FERIMENTY_UPDATE_VECTORS=1 cargo test -p ferimenty-licensing --test vectors`.
//! * `vector_files_verify_independently`: lee los archivos del disco y los ejecuta contra la API publica,
//!   tal como lo haria un consumidor.
//!
//! ADVERTENCIA: las claves de `keys.json` son de PRUEBA y publicas. Jamas se usan en produccion.

mod common;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use common::*;
use ed25519_dalek::{Signer, SigningKey};
use ferimenty_licensing::canon;
use ferimenty_licensing::error::VerifyError;
use ferimenty_licensing::eval::{EvalEnv, LicenseState, evaluate_token};
use ferimenty_licensing::integrity::{IntegrityFlag, IntegrityMask, MASK_VERSION, MaskError};
use ferimenty_licensing::keys::{ROOT_KID, TrustStore};
use ferimenty_licensing::license::{License, seal_license, verify_license};
use ferimenty_licensing::lifecycle::{TicketError, TicketRecord};
use ferimenty_licensing::possession::{
    Expected, http_destination, sign_possession, verify_possession,
};
use ferimenty_licensing::quota::{
    Decision, DenyReason, Grant, Ledger, LedgerEvent, PremiumSource, PremiumSourceKind,
    RefundCause, Request, Reserve, Rights, WebPeriod, decide,
};
use ferimenty_licensing::revocation::{RevocationList, seal_revocation, verify_revocation};
use ferimenty_licensing::ticket::{Ticket, seal_ticket, verify_ticket};
use ferimenty_licensing::time::day_index;
use ferimenty_licensing::types::{Effort, Mode, ReserveSource, TicketKind};
use ferimenty_licensing::wire::{self, MAGIC_LICENSE};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::PathBuf;

const SVC: &str = "svc-2026-11";

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/vectors")
}

fn err_name(e: &VerifyError) -> &'static str {
    match e {
        VerifyError::Malformed(_) => "Malformed",
        VerifyError::UnsupportedVersion(_) => "UnsupportedVersion",
        VerifyError::UnknownCriticalField(_) => "UnknownCriticalField",
        VerifyError::NonCanonical => "NonCanonical",
        VerifyError::UnknownKey(_) => "UnknownKey",
        VerifyError::KeyRevoked(_) => "KeyRevoked",
        VerifyError::KeyRetired(_) => "KeyRetired",
        VerifyError::BadSignature => "BadSignature",
        VerifyError::InvalidClaims(_) => "InvalidClaims",
    }
}

/// Firma bytes de carga arbitrarios (para forjar casos invalidos pero bien firmados).
fn forge(magic: &str, kid: &str, payload: &[u8], sk: &SigningKey) -> String {
    let sig = sk.sign(&wire::signing_message(magic, kid, payload));
    format!(
        "{magic}.{kid}.{}.{}",
        B64.encode(payload),
        B64.encode(sig.to_bytes())
    )
}

fn forge_value(magic: &str, kid: &str, v: &Value, sk: &SigningKey) -> String {
    forge(magic, kid, &canon::to_vec(v).unwrap(), sk)
}

fn lic_value(l: &License) -> Value {
    serde_json::to_value(l).unwrap()
}

fn mutate(token: &str, f: impl FnOnce(&mut Value)) -> String {
    // Cambia la carga y CONSERVA la firma original: debe fallar con BadSignature.
    let parts: Vec<&str> = token.split('.').collect();
    let mut v: Value = serde_json::from_slice(&B64.decode(parts[2]).unwrap()).unwrap();
    f(&mut v);
    format!(
        "{}.{}.{}.{}",
        parts[0],
        parts[1],
        B64.encode(canon::to_vec(&v).unwrap()),
        parts[3]
    )
}

// ------------------------------------------------------------------ generacion

fn gen_keys() -> Value {
    json!({
        "_warning": "CLAVES DE PRUEBA PUBLICAS. Derivadas de la etiqueta 'FERIMENTY TEST ONLY KEY :: <etiqueta>' (SHA-256 = semilla Ed25519). NUNCA usar en produccion.",
        "test_only": true,
        "T0": T0,
        "T0_iso": "2026-11-20T12:00:00Z",
        "root": {"kid": ROOT_KID, "seed_hex": seed_hex(ROOT_KID), "pk_hex": pk_hex(ROOT_KID)},
        "service_keys": {
            "svc-2026-10": {"seed_hex": seed_hex("svc-2026-10"), "pk_hex": pk_hex("svc-2026-10"), "status": "retiring"},
            "svc-2026-11": {"seed_hex": seed_hex("svc-2026-11"), "pk_hex": pk_hex("svc-2026-11"), "status": "active"},
            "svc-leaked": {"seed_hex": seed_hex("svc-leaked"), "pk_hex": pk_hex("svc-leaked"), "status": "revoked"},
            "svc-rogue": {"seed_hex": seed_hex("svc-rogue"), "pk_hex": pk_hex("svc-rogue"), "status": "not in key set"}
        },
        "devices": {
            "device-A": {"seed_hex": seed_hex("device-A"), "pk_hex": pk_hex("device-A"), "did": did("device-A")},
            "device-B": {"seed_hex": seed_hex("device-B"), "pk_hex": pk_hex("device-B"), "did": did("device-B")},
            "device-revoked": {"seed_hex": seed_hex("device-revoked"), "pk_hex": pk_hex("device-revoked"), "did": did("device-revoked")}
        },
        "keyset_token": keyset_token(),
        "keyset_payload": serde_json::to_value(keyset_doc()).unwrap(),
        "keyset_rollback_token": ferimenty_licensing::keys::seal_keyset(
            &{ let mut d = keyset_doc(); d.serial = 3; d }, &test_sk(ROOT_KID)).unwrap(),
        "keyset_signed_by_service_key_token": ferimenty_licensing::keys::seal_keyset(
            &keyset_doc(), &test_sk(SVC)).unwrap()
    })
}

fn rev_list() -> RevocationList {
    let mut r = RevocationList::new(SVC, 3, T0 - 3600);
    r.jtis = vec!["lic-revoked-0001".into()];
    r.dids = vec![did("device-revoked")];
    r.blocked_builds = vec!["build-evil".into()];
    r.min_version = "0.1.0".into();
    r.normalize();
    r
}

fn gen_revocation() -> Value {
    let tok = seal_revocation(&rev_list(), &test_sk(SVC)).unwrap();
    json!({
        "_warning": "Claves de prueba. Lista firmada por svc-2026-11.",
        "token": tok,
        "payload": serde_json::to_value(rev_list()).unwrap(),
        "tampered_token": mutate(&tok, |v| { v["rev_epoch"] = json!(1); }),
        "signed_by_unknown_key_token": seal_revocation(&{ let mut r = rev_list(); r.kid = "svc-rogue".into(); r }, &test_sk("svc-rogue")).unwrap(),
    })
}

#[allow(clippy::too_many_arguments)]
fn lcase(
    name: &str,
    desc: &str,
    token: String,
    now: i64,
    hint: Option<i64>,
    last_seen: Option<i64>,
    rev: Option<&str>,
    state: &str,
    days_left: Option<u32>,
) -> Value {
    json!({
        "name": name, "description": desc, "token": token, "now": now,
        "server_time_hint": hint, "last_seen_time": last_seen,
        "app_version": "0.1.0", "build_id": "build-ok", "revocation_list": rev,
        "expect": {"state": state, "days_left": days_left}
    })
}

fn gen_licenses() -> Value {
    let sk = test_sk(SVC);
    let free = seal_license(&free_license(SVC, T0), &sk).unwrap();
    let prem = seal_license(&premium_license(SVC, T0, T0 + 10 * DAY), &sk).unwrap();
    let annual = seal_license(&premium_license(SVC, T0, T0 + 365 * DAY), &sk).unwrap();
    let rev = seal_revocation(&rev_list(), &sk).unwrap();
    let rev = Some(rev.as_str());
    let mut cases = vec![
        lcase(
            "free_valid",
            "gratis recien emitida",
            free.clone(),
            T0 + 3600,
            None,
            None,
            None,
            "Valid",
            None,
        ),
        lcase(
            "free_in_grace",
            "gratis a 60 h: paso exp (48 h) y sigue dentro de iat+72 h",
            free.clone(),
            T0 + 60 * 3600,
            None,
            None,
            None,
            "InGrace",
            None,
        ),
        lcase(
            "free_expired",
            "gratis a 80 h: fuera de la gracia de 72 h",
            free.clone(),
            T0 + 80 * 3600,
            None,
            None,
            None,
            "Expired",
            None,
        ),
        lcase(
            "premium_valid",
            "premium a 1 dia de emitida",
            prem.clone(),
            T0 + DAY,
            None,
            None,
            None,
            "Valid",
            None,
        ),
        lcase(
            "premium_banner_3_days",
            "premium a 3 dias de premium_hasta: banner",
            prem.clone(),
            T0 + 7 * DAY,
            None,
            None,
            None,
            "ExpiringSoon",
            Some(3),
        ),
        lcase(
            "premium_banner_edge_4_days",
            "exactamente 4 dias antes de premium_hasta",
            prem.clone(),
            T0 + 6 * DAY,
            None,
            None,
            None,
            "ExpiringSoon",
            Some(4),
        ),
        lcase(
            "premium_just_before_banner",
            "4 dias y 1 s antes: aun sin banner",
            prem.clone(),
            T0 + 6 * DAY - 1,
            None,
            None,
            None,
            "Valid",
            None,
        ),
        lcase(
            "premium_in_grace",
            "paso premium_hasta, dentro de la gracia unica de 3 dias",
            prem.clone(),
            T0 + 11 * DAY,
            None,
            None,
            None,
            "InGrace",
            None,
        ),
        lcase(
            "premium_expired",
            "paso exp = premium_hasta + 3 d",
            prem.clone(),
            T0 + 13 * DAY,
            None,
            None,
            None,
            "Expired",
            None,
        ),
        lcase(
            "annual_lease_capped_banner",
            "anual: exp topado a iat+35 d; banner 3 dias antes del tope",
            annual.clone(),
            T0 + 32 * DAY,
            None,
            None,
            None,
            "ExpiringSoon",
            Some(3),
        ),
        lcase(
            "annual_lease_capped_expired",
            "anual: vencido a los 35 dias aunque la suscripcion siga",
            annual.clone(),
            T0 + 35 * DAY,
            None,
            None,
            None,
            "Expired",
            None,
        ),
        lcase(
            "clock_rolled_back",
            "last_seen_time 1 h por delante de now: reloj retrocedido",
            free.clone(),
            T0 + 3600,
            None,
            Some(T0 + 7200),
            None,
            "ClockTampered",
            None,
        ),
        lcase(
            "clock_back_within_tolerance",
            "retroceso de 2 min: dentro de la tolerancia de 5 min",
            free.clone(),
            T0 + 3600,
            None,
            Some(T0 + 3600 + 120),
            None,
            "Valid",
            None,
        ),
        lcase(
            "clock_behind_server",
            "reloj local 10 min por detras del servidor",
            free.clone(),
            T0 + 3600,
            Some(T0 + 3600 + 600),
            None,
            None,
            "ClockTampered",
            None,
        ),
        lcase(
            "server_time_is_reference",
            "con ancla del servidor, los dias restantes se cuentan contra su hora (2 d - 60 s => 2)",
            prem.clone(),
            T0 + 8 * DAY,
            Some(T0 + 8 * DAY + 60),
            None,
            None,
            "ExpiringSoon",
            Some(2),
        ),
        lcase(
            "clock_set_back_two_days",
            "atacante atrasa el reloj 2 dias para alargar el lease: el ancla del servidor lo delata",
            prem.clone(),
            T0 + 6 * DAY,
            Some(T0 + 8 * DAY),
            None,
            None,
            "ClockTampered",
            None,
        ),
        lcase(
            "clock_forward_uses_server",
            "reloj local adelantado 2 dias, el servidor dice que es T0+1d",
            prem.clone(),
            T0 + 3 * DAY,
            Some(T0 + DAY),
            None,
            None,
            "Valid",
            None,
        ),
        lcase(
            "iat_in_the_future",
            "licencia emitida en el futuro respecto a la referencia",
            free.clone(),
            T0 - 3600,
            None,
            None,
            None,
            "ClockTampered",
            None,
        ),
        lcase(
            "revoked_jti",
            "jti en la lista de revocacion",
            seal_license(
                &{
                    let mut l = free_license(SVC, T0);
                    l.jti = "lic-revoked-0001".into();
                    l
                },
                &sk,
            )
            .unwrap(),
            T0 + 3600,
            None,
            None,
            rev,
            "Revoked",
            None,
        ),
        lcase(
            "revoked_device",
            "did (cnf) en la lista de revocacion",
            seal_license(
                &{
                    let mut l = free_license(SVC, T0);
                    l.cnf = did("device-revoked");
                    l
                },
                &sk,
            )
            .unwrap(),
            T0 + 3600,
            None,
            None,
            rev,
            "Revoked",
            None,
        ),
        lcase(
            "revocation_epoch_current",
            "rev_epoch 3 con lista de epoch 3",
            seal_license(
                &{
                    let mut l = free_license(SVC, T0);
                    l.rev_epoch = 3;
                    l
                },
                &sk,
            )
            .unwrap(),
            T0 + 3600,
            None,
            None,
            rev,
            "Valid",
            None,
        ),
        lcase(
            "revocation_list_stale",
            "la licencia exige rev_epoch 5 y el cliente tiene la lista 3",
            seal_license(
                &{
                    let mut l = free_license(SVC, T0);
                    l.rev_epoch = 5;
                    l
                },
                &sk,
            )
            .unwrap(),
            T0 + 3600,
            None,
            None,
            rev,
            "RevocationListStale",
            None,
        ),
        lcase(
            "revocation_list_missing",
            "la licencia exige rev_epoch 1 y no hay lista: no se falla abierto",
            seal_license(
                &{
                    let mut l = free_license(SVC, T0);
                    l.rev_epoch = 1;
                    l
                },
                &sk,
            )
            .unwrap(),
            T0 + 3600,
            None,
            None,
            None,
            "RevocationListStale",
            None,
        ),
        lcase(
            "version_too_old",
            "min_version de la licencia 9.0.0 con app 0.1.0",
            seal_license(
                &{
                    let mut l = free_license(SVC, T0);
                    l.min_version = "9.0.0".into();
                    l
                },
                &sk,
            )
            .unwrap(),
            T0 + 3600,
            None,
            None,
            None,
            "VersionTooOld",
            None,
        ),
        lcase(
            "signed_by_revoked_key",
            "firmada por svc-leaked (clave revocada)",
            seal_license(&free_license("svc-leaked", T0), &test_sk("svc-leaked")).unwrap(),
            T0 + 3600,
            None,
            None,
            None,
            "Revoked",
            None,
        ),
        lcase(
            "signed_by_unknown_kid",
            "kid svc-rogue ausente del conjunto de claves",
            seal_license(&free_license("svc-rogue", T0), &test_sk("svc-rogue")).unwrap(),
            T0 + 3600,
            None,
            None,
            None,
            "UnknownKey",
            None,
        ),
        lcase(
            "kid_known_but_wrong_key",
            "kid svc-2026-11 firmado con otra clave",
            seal_license(&free_license(SVC, T0), &test_sk("svc-rogue")).unwrap(),
            T0 + 3600,
            None,
            None,
            None,
            "BadSignature",
            None,
        ),
        lcase(
            "retiring_key_still_verifies",
            "svc-2026-10 en retiro verifica hasta verify_until",
            seal_license(&free_license("svc-2026-10", T0), &test_sk("svc-2026-10")).unwrap(),
            T0 + 3600,
            None,
            None,
            None,
            "Valid",
            None,
        ),
        lcase(
            "retiring_key_after_window",
            "svc-2026-10 despues de verify_until (T0+30 d)",
            seal_license(
                &premium_license("svc-2026-10", T0 + 29 * DAY, T0 + 60 * DAY),
                &test_sk("svc-2026-10"),
            )
            .unwrap(),
            T0 + 31 * DAY,
            None,
            None,
            None,
            "UnknownKey",
            None,
        ),
        lcase(
            "altered_field",
            "tope_dia 4 -> null con la firma original",
            mutate(&free, |v| v["tope_dia"] = Value::Null),
            T0 + 3600,
            None,
            None,
            None,
            "BadSignature",
            None,
        ),
        lcase(
            "altered_plan",
            "plan gratis -> premium con la firma original",
            mutate(&free, |v| v["plan"] = json!("premium")),
            T0 + 3600,
            None,
            None,
            None,
            "BadSignature",
            None,
        ),
        lcase(
            "altered_signature",
            "ultimo caracter de la firma cambiado",
            {
                let mut t = free.clone();
                let last = t.pop().unwrap();
                t.push(if last == 'A' { 'B' } else { 'A' });
                t
            },
            T0 + 3600,
            None,
            None,
            None,
            "BadSignature",
            None,
        ),
        lcase(
            "non_canonical_payload",
            "bien firmada pero con espacios: no canonica",
            forge(
                MAGIC_LICENSE,
                SVC,
                serde_json::to_string_pretty(&sorted(&lic_value(&free_license(SVC, T0))))
                    .unwrap()
                    .as_bytes(),
                &sk,
            ),
            T0 + 3600,
            None,
            None,
            None,
            "BadSignature",
            None,
        ),
        lcase(
            "unknown_critical_field",
            "crit lista x_future, que este cliente no entiende",
            forge_value(
                MAGIC_LICENSE,
                SVC,
                &{
                    let mut v = lic_value(&free_license(SVC, T0));
                    v["x_future"] = json!(1);
                    v["crit"] = json!(["x_future"]);
                    v
                },
                &sk,
            ),
            T0 + 3600,
            None,
            None,
            None,
            "VersionTooOld",
            None,
        ),
        lcase(
            "unknown_noncritical_field_ignored",
            "campo desconocido no critico: se ignora (compatibilidad hacia adelante)",
            forge_value(
                MAGIC_LICENSE,
                SVC,
                &{
                    let mut v = lic_value(&free_license(SVC, T0));
                    v["x_note"] = json!("hola");
                    v
                },
                &sk,
            ),
            T0 + 3600,
            None,
            None,
            None,
            "Valid",
            None,
        ),
        lcase(
            "unsupported_format_version",
            "ver = 2",
            forge_value(
                MAGIC_LICENSE,
                SVC,
                &{
                    let mut v = lic_value(&free_license(SVC, T0));
                    v["ver"] = json!(2);
                    v
                },
                &sk,
            ),
            T0 + 3600,
            None,
            None,
            None,
            "VersionTooOld",
            None,
        ),
        lcase(
            "float_in_payload",
            "numero no entero en la carga",
            forge(
                MAGIC_LICENSE,
                SVC,
                serde_json::to_string(&sorted(&{
                    let mut v = lic_value(&free_license(SVC, T0));
                    v["iat"] = json!(1.5);
                    v
                }))
                .unwrap()
                .as_bytes(),
                &sk,
            ),
            T0 + 3600,
            None,
            None,
            None,
            "BadSignature",
            None,
        ),
        lcase(
            "ticket_token_as_license",
            "un FTK1 presentado como licencia",
            seal_ticket(&ticket(SVC, T0), &sk).unwrap(),
            T0 + 3600,
            None,
            None,
            None,
            "BadSignature",
            None,
        ),
        lcase(
            "anonymous_premium_rejected",
            "sub_tipo instalacion con plan premium: reglas estructurales",
            forge_value(
                MAGIC_LICENSE,
                SVC,
                &{
                    let mut v = lic_value(&premium_license(SVC, T0, T0 + 10 * DAY));
                    v["sub_tipo"] = json!("instalacion");
                    v
                },
                &sk,
            ),
            T0 + 3600,
            None,
            None,
            None,
            "BadSignature",
            None,
        ),
        lcase(
            "double_grace_rejected",
            "exp = fuente_hasta + 6 d (gracia sumada dos veces)",
            forge_value(
                MAGIC_LICENSE,
                SVC,
                &{
                    let mut l = premium_license(SVC, T0, T0 + 10 * DAY);
                    l.exp = T0 + 16 * DAY;
                    lic_value(&l)
                },
                &sk,
            ),
            T0 + 3600,
            None,
            None,
            None,
            "BadSignature",
            None,
        ),
        lcase(
            "lease_over_35_days_rejected",
            "exp = iat + 40 d con suscripcion anual",
            forge_value(
                MAGIC_LICENSE,
                SVC,
                &{
                    let mut l = premium_license(SVC, T0, T0 + 365 * DAY);
                    l.exp = T0 + 40 * DAY;
                    lic_value(&l)
                },
                &sk,
            ),
            T0 + 3600,
            None,
            None,
            None,
            "BadSignature",
            None,
        ),
    ];
    cases.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
    json!({
        "_warning": "Claves de prueba (keys.json). `trust` = conjunto de claves de keys.json::keyset_token verificado con la raiz.",
        "cases": cases
    })
}

fn gen_tickets() -> Value {
    let sk = test_sk(SVC);
    let tk = seal_ticket(&ticket(SVC, T0), &sk).unwrap();
    let mut regen = ticket(SVC, T0);
    regen.tid = "tkt-0002".into();
    regen.tipo = TicketKind::Regen;
    regen.parent_tid = Some("tkt-0001".into());
    regen.reserva.fuente = ReserveSource::Regen;
    let tv = |name: &str, desc: &str, token: String, now: i64, expect: &str| json!({"name": name, "description": desc, "token": token, "now": now, "expect": expect});
    let verify = vec![
        tv(
            "valid_video_ticket",
            "FTK1 de video valido",
            tk.clone(),
            T0,
            "ok",
        ),
        tv(
            "valid_regen_ticket",
            "FTK1 regen con parent_tid",
            seal_ticket(&regen, &sk).unwrap(),
            T0,
            "ok",
        ),
        tv(
            "altered_field",
            "esfuerzo medium -> high con la firma original",
            mutate(&tk, |v| v["esfuerzo"] = json!("high")),
            T0,
            "BadSignature",
        ),
        tv(
            "altered_did",
            "did cambiado: ticket de otro dispositivo",
            mutate(&tk, |v| v["did"] = json!(did("device-B"))),
            T0,
            "BadSignature",
        ),
        tv(
            "unknown_kid",
            "kid svc-rogue",
            seal_ticket(&ticket("svc-rogue", T0), &test_sk("svc-rogue")).unwrap(),
            T0,
            "UnknownKey",
        ),
        tv(
            "revoked_key",
            "firmado por svc-leaked",
            seal_ticket(&ticket("svc-leaked", T0), &test_sk("svc-leaked")).unwrap(),
            T0,
            "KeyRevoked",
        ),
        tv(
            "license_token_as_ticket",
            "una FRL1 presentada como ticket",
            seal_license(&free_license(SVC, T0), &sk).unwrap(),
            T0,
            "Malformed",
        ),
        tv(
            "regen_without_parent",
            "regen sin parent_tid, bien firmado",
            forge_value(
                "FTK1",
                SVC,
                &{
                    let mut t = regen.clone();
                    t.parent_tid = None;
                    serde_json::to_value(&t).unwrap()
                },
                &sk,
            ),
            T0,
            "InvalidClaims",
        ),
        tv(
            "extra_with_high_rejected",
            "reserva extra con esfuerzo high (Q-06)",
            forge_value(
                "FTK1",
                SVC,
                &{
                    let mut t = ticket(SVC, T0);
                    t.esfuerzo = Effort::High;
                    t.reserva.fuente = ReserveSource::Extra;
                    t.reserva.grant_id = Some("g1".into());
                    serde_json::to_value(&t).unwrap()
                },
                &sk,
            ),
            T0,
            "InvalidClaims",
        ),
        tv(
            "activation_window_too_long",
            "activar_hasta = emitido + 7 h",
            forge_value(
                "FTK1",
                SVC,
                &{
                    let mut t = ticket(SVC, T0);
                    t.activar_hasta = T0 + 7 * 3600;
                    serde_json::to_value(&t).unwrap()
                },
                &sk,
            ),
            T0,
            "InvalidClaims",
        ),
        tv(
            "unknown_critical_field",
            "crit con campo desconocido",
            forge_value(
                "FTK1",
                SVC,
                &{
                    let mut v = serde_json::to_value(ticket(SVC, T0)).unwrap();
                    v["crit"] = json!(["x_future"]);
                    v
                },
                &sk,
            ),
            T0,
            "UnknownCriticalField",
        ),
    ];
    let a = did("device-A");
    let b = did("device-B");
    let step = |op: &str,
                op_id: &str,
                d: &str,
                now: i64,
                verified: bool,
                expect: &str,
                refund: Option<(&str, &str, u32)>| {
        json!({
            "op": op, "op_id": op_id, "did": d, "now": now, "verified": verified, "expect": expect,
            "refund": refund.map(|(f, p, c)| json!({"fuente": f, "periodo": p, "cantidad": c}))
        })
    };
    let lifecycle = vec![
        json!({"name": "happy_path", "description": "activar y completar", "ticket": tk, "steps": [
            step("activate", "op-a1", &a, T0 + 60, false, "ok", None),
            step("complete", "op-c1", &a, T0 + 600, false, "ok", None),
        ]}),
        json!({"name": "single_consumption", "description": "otra operacion sobre un ticket activado se rechaza", "ticket": tk, "steps": [
            step("activate", "op-a1", &a, T0 + 60, false, "ok", None),
            step("activate", "op-a2", &a, T0 + 61, false, "AlreadyConsumed", None),
        ]}),
        json!({"name": "retry_same_operation", "description": "reintento de la misma op_id: replayed, sin otro consumo", "ticket": tk, "steps": [
            step("activate", "op-a1", &a, T0 + 60, false, "ok", None),
            step("activate", "op-a1", &a, T0 + 62, false, "replayed", None),
            step("complete", "op-c1", &a, T0 + 600, false, "ok", None),
            step("complete", "op-c1", &a, T0 + 601, false, "replayed", None),
            step("complete", "op-c2", &a, T0 + 602, false, "AlreadyClosed", None),
        ]}),
        json!({"name": "wrong_device", "description": "otro dispositivo no puede usar el ticket", "ticket": tk, "steps": [
            step("activate", "op-x", &b, T0 + 60, false, "WrongDevice", None),
            step("activate", "op-a1", &a, T0 + 61, false, "ok", None),
        ]}),
        json!({"name": "expires_unactivated_refunds", "description": "vence sin activar: devuelve la unidad, una sola vez", "ticket": tk, "steps": [
            step("tick", "", &a, T0 + 900, false, "ok", None),
            step("tick", "", &a, T0 + 901, false, "ok", Some(("dia", "2026-11-20", 1))),
            step("tick", "", &a, T0 + 902, false, "ok", None),
            step("activate", "op-a1", &a, T0 + 903, false, "Expired", None),
        ]}),
        json!({"name": "activate_at_deadline_inclusive", "description": "now == activar_hasta aun activa", "ticket": tk, "steps": [
            step("activate", "op-a1", &a, T0 + 900, false, "ok", None),
        ]}),
        json!({"name": "race_activate_after_expiry", "description": "activar un instante tarde: expira y repone", "ticket": tk, "steps": [
            step("activate", "op-a1", &a, T0 + 901, false, "Expired", Some(("dia", "2026-11-20", 1))),
        ]}),
        json!({"name": "expires_after_activation_counts_as_used", "description": "vence tras activar (12 h): sin reposicion", "ticket": tk, "steps": [
            step("activate", "op-a1", &a, T0 + 60, false, "ok", None),
            step("complete", "op-c1", &a, T0 + 60 + 12 * 3600 + 1, false, "Expired", None),
        ]}),
        json!({"name": "void_requires_evidence", "description": "anular exige fallo verificable; una vez devuelve la unidad", "ticket": tk, "steps": [
            step("activate", "op-a1", &a, T0 + 60, false, "ok", None),
            step("void", "op-v0", &a, T0 + 120, false, "NotVerifiable", None),
            step("void", "op-v1", &a, T0 + 121, true, "ok", Some(("dia", "2026-11-20", 1))),
            step("void", "op-v1", &a, T0 + 122, true, "replayed", None),
        ]}),
        json!({"name": "complete_without_activation", "description": "cerrar sin activar", "ticket": tk, "steps": [
            step("complete", "op-c1", &a, T0 + 60, false, "NotActivated", None),
        ]}),
    ];
    let proof_body = br#"{"tid":"tkt-0001"}"#;
    let da = test_sk("device-A");
    let pp = sign_possession(
        &da,
        "POST",
        "/v1/tickets/tkt-0001/activar",
        proof_body,
        "op-a1",
        T0,
        T0 + 120,
    )
    .unwrap();
    let possession = json!({
        "_warning": "Claves de prueba. Firma de la peticion con la clave Ed25519 del dispositivo.",
        "device_pk_hex": pk_hex("device-A"),
        "request": {"method": "POST", "dest": "/v1/tickets/tkt-0001/activar", "body": String::from_utf8_lossy(proof_body), "op_id": "op-a1"},
        "token": pp,
        "http": http_possession_vectors(proof_body),
        "cases": [
            {"name": "valid", "now": T0 + 30, "expect": "ok"},
            {"name": "expired_window", "now": T0 + 121, "expect": "InvalidClaims"},
            {"name": "not_yet_valid", "now": T0 - 121, "expect": "InvalidClaims"},
            {"name": "other_device_key", "device_pk_hex": pk_hex("device-B"), "now": T0 + 30, "expect": "InvalidClaims"},
            {"name": "other_body", "body": "{\"tid\":\"tkt-0009\"}", "now": T0 + 30, "expect": "InvalidClaims"},
            {"name": "other_op_id", "op_id": "op-zzz", "now": T0 + 30, "expect": "InvalidClaims"},
            {"name": "other_destination", "dest": "/v1/tickets/tkt-0001/completar", "now": T0 + 30, "expect": "InvalidClaims"},
            {"name": "other_method", "method": "GET", "now": T0 + 30, "expect": "InvalidClaims"},
        ]
    });
    json!({"_warning": "Claves de prueba.", "verify": verify, "lifecycle": lifecycle, "possession": possession})
}

fn http_possession_vectors(body: &[u8]) -> Value {
    let host = "API.Ferimenty.com";
    let target = "/v1/tickets/tkt-0001/activar?b=2&a=%2f&a=%2F&empty=";
    let destination = http_destination(host, target).unwrap();
    let proof = sign_possession(
        &test_sk("device-A"),
        "POST",
        &destination,
        body,
        "op-http",
        T0,
        T0 + 120,
    )
    .unwrap();
    json!({
        "request": {
            "host": host, "path_and_query": target, "method": "POST",
            "body": String::from_utf8_lossy(body), "op_id": "op-http"
        },
        "destination": "api.ferimenty.com/v1/tickets/tkt-0001/activar?b=2&a=%2f&a=%2F&empty=",
        "token": proof,
        "cases": [
            {"name": "host_mixto", "host": host, "path_and_query": target, "expect": "ok"},
            {"name": "host_minusculas", "host": "api.ferimenty.com", "path_and_query": target, "expect": "ok"},
            {"name": "host_distinto", "host": "ferimenty.com", "path_and_query": target, "expect": "InvalidClaims"},
            {"name": "orden_query_distinto", "host": host, "path_and_query": "/v1/tickets/tkt-0001/activar?a=%2f&b=2&a=%2F&empty=", "expect": "InvalidClaims"},
            {"name": "escape_distinto", "host": host, "path_and_query": "/v1/tickets/tkt-0001/activar?b=2&a=%2F&a=%2F&empty=", "expect": "InvalidClaims"},
            {"name": "sin_parametro_vacio", "host": host, "path_and_query": "/v1/tickets/tkt-0001/activar?b=2&a=%2f&a=%2F", "expect": "InvalidClaims"},
        ],
        "rejected": [
            {"host": "", "path_and_query": target},
            {"host": "https://api.ferimenty.com", "path_and_query": target},
            {"host": "api.ferimenty.com:443", "path_and_query": target},
            {"host": "api.ferimenty.com.", "path_and_query": target},
            {"host": "user@api.ferimenty.com", "path_and_query": target},
            {"host": host, "path_and_query": "https://api.ferimenty.com/v1/tickets"},
            {"host": host, "path_and_query": "/v1/tickets#frag"},
            {"host": host, "path_and_query": "/v1/tickets?q=raw space"},
            {"host": host, "path_and_query": "/v1/tickets?q=%2"},
            {"host": host, "path_and_query": "/v1\\tickets"},
        ],
    })
}

fn integrity_vectors() -> Value {
    let flags: Vec<_> = IntegrityFlag::ALL
        .iter()
        .map(|flag| json!({"name": flag.name(), "bit": flag.bit()}))
        .collect();
    let cases: Vec<_> = [0, 1, 2, 4, 8, 16, 32, 33, 63]
        .into_iter()
        .map(|mask| {
            let decoded = IntegrityMask::decode(MASK_VERSION, mask).unwrap();
            let names: Vec<_> = decoded
                .flags()
                .into_iter()
                .map(IntegrityFlag::name)
                .collect();
            json!({"mask": mask, "flags": names, "clean": decoded.is_clean()})
        })
        .collect();
    json!({
        "version": MASK_VERSION,
        "flags": flags,
        "cases": cases,
        "rejected": [
            {"version": 0, "mask": 0, "error": "UnsupportedVersion", "detail": 0},
            {"version": 2, "mask": 64, "error": "UnsupportedVersion", "detail": 2},
            {"version": 1, "mask": 64, "error": "UnknownBits", "detail": 64},
            {"version": 1, "mask": 127, "error": "UnknownBits", "detail": 64},
            {"version": 1, "mask": u32::MAX, "error": "UnknownBits", "detail": u32::MAX - 63},
        ],
    })
}

fn canonical_vectors() -> Value {
    let inputs = vec![
        json!({"b": 2, "a": 1}),
        json!({"z": [1, 2, {"y": null, "x": true}], "k": "a\"b\\c\n\t\u{1}"}),
        json!({"\u{1F600}": 1, "\u{e000}": 2, "a": 3}),
        json!({"n": -9_007_199_254_740_991_i64, "m": 0, "txt": "ñandú \u{2028}"}),
        serde_json::to_value(free_license("svc-2026-11", T0)).unwrap(),
    ];
    let cases: Vec<Value> = inputs
        .into_iter()
        .map(|i| {
            let c = canon::to_vec(&i).unwrap();
            json!({"input": i, "canonical": String::from_utf8(c.clone()).unwrap(), "sha256": canon::sha256_hex(&c)})
        })
        .collect();
    json!({
        "_note": "RFC 8785 restringido a enteros |n|<=2^53-1; claves por unidades UTF-16 (U+1F600 antes que U+E000).",
        "cases": cases,
        "rejected": [
            {"json": "{\"x\":1.5}", "why": "decimal"},
            {"json": "{\"x\":1.0}", "why": "decimal con .0"},
            {"json": "{\"x\":9007199254740992}", "why": "supera 2^53-1"},
            {"json": "{\"a\": 1}", "why": "no canonico: espacio"},
            {"json": "{\"b\":1,\"a\":2}", "why": "no canonico: orden"}
        ]
    })
}

// ---- cuotas

fn rq(id: &str, kind: TicketKind, parent: Option<&str>, effort: Effort, mode: Mode) -> Request {
    Request {
        request_id: format!("req-{id}"),
        tid: format!("tid-{id}"),
        kind,
        parent_tid: parent.map(String::from),
        effort,
        mode,
    }
}

fn allow(source: ReserveSource, day: i64, units: u32, grant: Option<&str>) -> Decision {
    Decision::Allow {
        reserve: Reserve {
            source,
            day,
            units,
            grant_id: grant.map(String::from),
        },
        replayed: false,
    }
}

fn dstep(now: i64, r: Request, expect: Decision) -> Value {
    json!({"op": "decide", "now": now, "request": r, "expect": expect})
}

fn quota_scenarios() -> Value {
    let d0 = day_index(T0);
    let free = Rights::free();
    let video = |id: &str| rq(id, TicketKind::Video, None, Effort::Medium, Mode::Local);
    let sc = |name: &str, desc: &str, rights: &Rights, steps: Vec<Value>| json!({"name": name, "description": desc, "rights": rights, "steps": steps});
    let mut out = vec![];

    // 1) Q-01 + DD-3: 4 por dia UTC, reinicio a las 00:00 UTC.
    let mut s = vec![];
    for i in 1..=4 {
        s.push(dstep(
            T0 + i,
            video(&format!("v{i}")),
            allow(ReserveSource::Dia, d0, 1, None),
        ));
    }
    s.push(dstep(
        T0 + 10,
        video("v5"),
        Decision::Deny(DenyReason::DailyVideoLimit {
            retry_at: (d0 + 1) * DAY,
        }),
    ));
    s.push(dstep(
        (d0 + 1) * DAY,
        video("v6"),
        allow(ReserveSource::Dia, d0 + 1, 1, None),
    ));
    out.push(sc(
        "free_four_per_utc_day",
        "Q-01: 4 por dia UTC; a las 00:00 UTC reinicia",
        &free,
        s,
    ));

    // 2) Q-03: high denegado a gratis aunque haya cupo.
    out.push(sc(
        "free_never_high",
        "Q-03: gratis no obtiene high",
        &free,
        vec![
            dstep(
                T0,
                rq("h1", TicketKind::Video, None, Effort::High, Mode::Local),
                Decision::Deny(DenyReason::EffortNotAllowed),
            ),
            dstep(
                T0,
                rq("l1", TicketKind::Video, None, Effort::Low, Mode::Mcp),
                allow(ReserveSource::Dia, d0, 1, None),
            ),
        ],
    ));

    // 3) Q-06: extras tras agotar el dia, caducan a 30 dias.
    let g = Grant::videos_extra("gr-1", 2, T0);
    let mut s = vec![json!({"op": "grant", "grant": g})];
    for i in 1..=4 {
        s.push(dstep(
            T0 + i,
            video(&format!("v{i}")),
            allow(ReserveSource::Dia, d0, 1, None),
        ));
    }
    s.push(dstep(
        T0 + 5,
        video("e1"),
        allow(ReserveSource::Extra, d0, 1, Some("gr-1")),
    ));
    s.push(dstep(
        T0 + 6,
        video("e2"),
        allow(ReserveSource::Extra, d0, 1, Some("gr-1")),
    ));
    s.push(dstep(
        T0 + 7,
        video("e3"),
        Decision::Deny(DenyReason::DailyVideoLimit {
            retry_at: (d0 + 1) * DAY,
        }),
    ));
    s.push(dstep(
        T0 + 8,
        rq("eh", TicketKind::Video, None, Effort::High, Mode::Local),
        Decision::Deny(DenyReason::EffortNotAllowed),
    ));
    out.push(sc(
        "free_extra_after_day_exhausted",
        "Q-06: videos_extra solo tras agotar los 4 del dia",
        &free,
        s,
    ));

    let g = Grant::videos_extra("gr-2", 2, T0);
    let day_after_expiry = d0 + 31;
    let mut s = vec![json!({"op": "grant", "grant": g})];
    for i in 1..=4 {
        s.push(dstep(
            day_after_expiry * DAY + i,
            video(&format!("w{i}")),
            allow(ReserveSource::Dia, day_after_expiry, 1, None),
        ));
    }
    s.push(dstep(
        day_after_expiry * DAY + 9,
        video("w5"),
        Decision::Deny(DenyReason::DailyVideoLimit {
            retry_at: (day_after_expiry + 1) * DAY,
        }),
    ));
    out.push(sc(
        "extra_expired_after_30_days",
        "Q-06: la concesion caduco a los 30 dias",
        &free,
        s,
    ));

    // 4) Q-04 regeneracion gratis.
    let mut s = vec![dstep(
        T0,
        video("p"),
        allow(ReserveSource::Dia, d0, 1, None),
    )];
    for i in 1..=6 {
        s.push(dstep(
            T0 + i,
            rq(
                &format!("r{i}"),
                TicketKind::Regen,
                Some("tid-p"),
                Effort::Medium,
                Mode::Local,
            ),
            allow(ReserveSource::Regen, d0, 1, None),
        ));
    }
    s.push(dstep(
        T0 + 7,
        rq(
            "r7",
            TicketKind::Regen,
            Some("tid-p"),
            Effort::Medium,
            Mode::Local,
        ),
        Decision::Deny(DenyReason::RegenPerVideoLimit),
    ));
    s.push(dstep(
        T0 + 8,
        rq(
            "rx",
            TicketKind::Regen,
            Some("tid-nope"),
            Effort::Medium,
            Mode::Local,
        ),
        Decision::Deny(DenyReason::UnknownParent),
    ));
    out.push(sc(
        "free_regen_six_per_video",
        "Q-04: 6 regeneraciones por video",
        &free,
        s,
    ));

    let mut s = vec![];
    for v in 0..4 {
        s.push(dstep(
            T0 + v,
            video(&format!("p{v}")),
            allow(ReserveSource::Dia, d0, 1, None),
        ));
    }
    let mut n = 0;
    'o: for v in 0..4 {
        for _ in 0..6 {
            n += 1;
            if n > 20 {
                break 'o;
            }
            s.push(dstep(
                T0 + 100 + n,
                rq(
                    &format!("q{n}"),
                    TicketKind::Regen,
                    Some(&format!("tid-p{v}")),
                    Effort::Low,
                    Mode::Local,
                ),
                allow(ReserveSource::Regen, d0, 1, None),
            ));
        }
    }
    s.push(dstep(
        T0 + 200,
        rq(
            "q21",
            TicketKind::Regen,
            Some("tid-p3"),
            Effort::Low,
            Mode::Local,
        ),
        Decision::Deny(DenyReason::RegenPerDayLimit {
            retry_at: (d0 + 1) * DAY,
        }),
    ));
    out.push(sc(
        "free_regen_twenty_per_day",
        "Q-04: 20 regeneraciones por dia",
        &free,
        s,
    ));

    // 5) Q-12/DD-12: premium local sin topes.
    let prem = Rights {
        sources: vec![PremiumSource {
            kind: PremiumSourceKind::Suscripcion,
            desde: T0 - DAY,
            hasta: T0 + 30 * DAY,
        }],
        web_period: None,
    };
    let mut s = vec![];
    for i in 0..30 {
        let mode = if i % 2 == 0 { Mode::Local } else { Mode::Mcp };
        s.push(dstep(
            T0 + i,
            rq(
                &format!("pv{i}"),
                TicketKind::Video,
                None,
                Effort::High,
                mode,
            ),
            allow(ReserveSource::Libre, d0, 0, None),
        ));
    }
    s.push(dstep(
        T0 + 99,
        rq(
            "prg",
            TicketKind::Regen,
            Some("tid-pv0"),
            Effort::High,
            Mode::Local,
        ),
        allow(ReserveSource::Libre, d0, 0, None),
    ));
    out.push(sc(
        "premium_local_unlimited",
        "Q-12: sin topes en local ni MCP, high permitido",
        &prem,
        s,
    ));

    // 6) Q-07: creditos web, tope 40 por periodo.
    let wp = Rights {
        web_period: Some(WebPeriod {
            start_day: d0 - 5,
            end_day: d0 + 24,
        }),
        ..prem.clone()
    };
    let mut s = vec![];
    for i in 1..=20 {
        s.push(dstep(
            T0 + i,
            rq(
                &format!("wc{i}"),
                TicketKind::Video,
                None,
                Effort::High,
                Mode::Web,
            ),
            allow(ReserveSource::Credito, d0, 4, None),
        ));
    }
    s.push(dstep(
        T0 + 30,
        rq("wc21", TicketKind::Video, None, Effort::Low, Mode::Web),
        Decision::Deny(DenyReason::WebCreditsExhausted {
            retry_at: (d0 + 25) * DAY,
        }),
    ));
    s.push(dstep(
        T0 + 31,
        rq("loc", TicketKind::Video, None, Effort::High, Mode::Local),
        allow(ReserveSource::Libre, d0, 0, None),
    ));
    out.push(sc(
        "premium_web_credit_cap",
        "Q-07: 20 videos high = 40 creditos; el 21 se deniega; local sigue libre",
        &wp,
        s,
    ));

    let gift = Rights {
        sources: vec![PremiumSource {
            kind: PremiumSourceKind::PaseDia,
            desde: T0 - DAY,
            hasta: T0 + 3 * DAY,
        }],
        web_period: None,
    };
    let mut s = vec![];
    for i in 1..=3 {
        s.push(dstep(
            T0 + i,
            rq(
                &format!("g{i}"),
                TicketKind::Video,
                None,
                Effort::Low,
                Mode::Web,
            ),
            allow(ReserveSource::Credito, d0, 2, None),
        ));
    }
    s.push(dstep(
        T0 + 10,
        rq("g4", TicketKind::Video, None, Effort::Low, Mode::Web),
        Decision::Deny(DenyReason::WebCreditsExhausted {
            retry_at: (d0 + 1) * DAY,
        }),
    ));
    s.push(dstep(
        (d0 + 1) * DAY,
        rq("g5", TicketKind::Video, None, Effort::Medium, Mode::Web),
        allow(ReserveSource::Credito, d0 + 1, 3, None),
    ));
    out.push(sc(
        "gift_days_three_credits_per_day",
        "Q-07: en dias de regalo, 3 creditos/dia en web",
        &gift,
        s,
    ));

    // 7) H-04: la reposicion vuelve a su dia original.
    let mut s = vec![];
    for i in 1..=4 {
        s.push(dstep(
            T0 + i,
            video(&format!("v{i}")),
            allow(ReserveSource::Dia, d0, 1, None),
        ));
    }
    s.push(dstep(
        T0 + 10,
        video("v5"),
        Decision::Deny(DenyReason::DailyVideoLimit {
            retry_at: (d0 + 1) * DAY,
        }),
    ));
    s.push(json!({"op": "refund", "tid": "tid-v3", "at": T0 + 20, "cause": RefundCause::Expired}));
    s.push(dstep(
        T0 + 30,
        video("v6"),
        allow(ReserveSource::Dia, d0, 1, None),
    ));
    s.push(dstep(
        T0 + 31,
        video("v7"),
        Decision::Deny(DenyReason::DailyVideoLimit {
            retry_at: (d0 + 1) * DAY,
        }),
    ));
    out.push(sc(
        "refund_returns_to_original_day",
        "H-04: reponer libera su dia original",
        &free,
        s,
    ));

    let mut s = vec![];
    for i in 1..=4 {
        s.push(dstep(
            (d0 + 1) * DAY - 100 + i,
            video(&format!("a{i}")),
            allow(ReserveSource::Dia, d0, 1, None),
        ));
    }
    s.push(json!({"op": "refund", "tid": "tid-a4", "at": (d0 + 1) * DAY + 60, "cause": RefundCause::Expired}));
    for i in 1..=4 {
        s.push(dstep(
            (d0 + 1) * DAY + 100 + i,
            video(&format!("b{i}")),
            allow(ReserveSource::Dia, d0 + 1, 1, None),
        ));
    }
    s.push(dstep(
        (d0 + 1) * DAY + 200,
        video("b5"),
        Decision::Deny(DenyReason::DailyVideoLimit {
            retry_at: (d0 + 2) * DAY,
        }),
    ));
    out.push(sc(
        "refund_across_midnight_gives_no_extra",
        "H-04: reposicion tras 00:00 UTC no suma al dia nuevo",
        &free,
        s,
    ));

    // 8) idempotencia.
    out.push(sc("idempotent_request", "mismo request_id: misma reserva, sin descontar", &free, vec![
        dstep(T0, video("i1"), allow(ReserveSource::Dia, d0, 1, None)),
        json!({"op": "decide", "now": T0 + 1, "request": video("i1"), "expect": Decision::Allow { reserve: Reserve { source: ReserveSource::Dia, day: d0, units: 1, grant_id: None }, replayed: true }}),
        dstep(T0 + 2, video("i2"), allow(ReserveSource::Dia, d0, 1, None)),
    ]));

    // 9) bad request
    out.push(sc(
        "bad_requests",
        "regen sin parent o video con parent",
        &free,
        vec![
            dstep(
                T0,
                rq("b1", TicketKind::Regen, None, Effort::Low, Mode::Local),
                Decision::Deny(DenyReason::BadRequest),
            ),
            dstep(
                T0,
                rq("b2", TicketKind::Video, Some("x"), Effort::Low, Mode::Local),
                Decision::Deny(DenyReason::BadRequest),
            ),
        ],
    ));

    // 10) union de fuentes (Q-05) y Q-09
    let un = Rights {
        sources: vec![
            PremiumSource {
                kind: PremiumSourceKind::PaseDia,
                desde: T0 - DAY,
                hasta: T0 + DAY,
            },
            PremiumSource {
                kind: PremiumSourceKind::Suscripcion,
                desde: T0 - 10 * DAY,
                hasta: T0 + 5 * DAY,
            },
        ],
        web_period: None,
    };
    out.push(sc("union_of_sources_is_max_not_sum", "Q-05: premium_hasta = max(fuentes); tras el max vuelve a gratis y los usos premium no cuentan", &un, vec![
        dstep(T0, rq("u1", TicketKind::Video, None, Effort::High, Mode::Local), allow(ReserveSource::Libre, d0, 0, None)),
        dstep(T0 + 5 * DAY, video("u2"), allow(ReserveSource::Dia, d0 + 5, 1, None)),
        dstep(T0 + 5 * DAY + 1, rq("u3", TicketKind::Video, None, Effort::High, Mode::Local), Decision::Deny(DenyReason::EffortNotAllowed)),
    ]));

    json!({"_note": "Cada escenario parte de un ledger vacio. Pasos: grant | decide (si Allow no replayed se registra) | refund.", "scenarios": out})
}

fn generate() -> BTreeMap<&'static str, Value> {
    BTreeMap::from([
        ("keys.json", gen_keys()),
        ("canonical.json", canonical_vectors()),
        ("licenses.json", gen_licenses()),
        ("tickets.json", gen_tickets()),
        ("revocation.json", gen_revocation()),
        ("quota.json", quota_scenarios()),
        ("integrity.json", integrity_vectors()),
    ])
}

/// Copia con las claves de todos los objetos ordenadas. Los archivos de vectores se generan así
/// para no depender de la característica `preserve_order` de `serde_json`, que otros crates del
/// workspace (p. ej. `bson`, vía `mongodb`) activan por unificación de características.
fn sorted(v: &Value) -> Value {
    match v {
        Value::Object(m) => {
            let mut entries: Vec<_> = m.iter().collect();
            entries.sort_by(|a, b| a.0.cmp(b.0));
            Value::Object(
                entries
                    .into_iter()
                    .map(|(k, x)| (k.clone(), sorted(x)))
                    .collect(),
            )
        }
        Value::Array(a) => Value::Array(a.iter().map(sorted).collect()),
        other => other.clone(),
    }
}

#[test]
fn vectors_are_up_to_date() {
    let update = std::env::var("FERIMENTY_UPDATE_VECTORS").is_ok();
    for (name, v) in generate() {
        let text = format!("{}\n", serde_json::to_string_pretty(&sorted(&v)).unwrap());
        let path = dir().join(name);
        if update {
            std::fs::write(&path, &text).unwrap();
        } else {
            let on_disk = std::fs::read_to_string(&path).unwrap_or_default();
            assert_eq!(
                on_disk, text,
                "{name} desactualizado: FERIMENTY_UPDATE_VECTORS=1 cargo test -p ferimenty-licensing --test vectors"
            );
        }
    }
}

// ------------------------------------------------------------------ consumidor

fn load(name: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(dir().join(name)).unwrap()).unwrap()
}

fn hex_pk(h: &str) -> ed25519_dalek::VerifyingKey {
    ed25519_dalek::VerifyingKey::from_bytes(&hex::decode(h).unwrap().try_into().unwrap()).unwrap()
}

fn consumer_trust(keys: &Value) -> TrustStore {
    let root = hex_pk(keys["root"]["pk_hex"].as_str().unwrap());
    let mut t = TrustStore::root_only(root);
    t.apply_keyset(
        keys["keyset_token"].as_str().unwrap(),
        &root,
        keys["T0"].as_i64().unwrap(),
    )
    .unwrap();
    t
}

fn state_of(v: &Value) -> (String, Option<u32>) {
    (
        v["state"].as_str().unwrap().into(),
        v["days_left"].as_u64().map(|d| d as u32),
    )
}

#[test]
fn http_possession_and_integrity_vectors() {
    let tickets = load("tickets.json");
    let p = &tickets["possession"];
    let http = &p["http"];
    let pk = hex_pk(p["device_pk_hex"].as_str().unwrap());
    let token = http["token"].as_str().unwrap();
    let request = &http["request"];
    let destination = |item: &Value| {
        http_destination(
            item["host"].as_str().unwrap(),
            item["path_and_query"].as_str().unwrap(),
        )
    };
    assert_eq!(
        destination(request).unwrap(),
        http["destination"].as_str().unwrap()
    );
    for case in http["cases"].as_array().unwrap() {
        let dest = destination(case).unwrap();
        let r = Expected {
            dest: &dest,
            method: request["method"].as_str().unwrap(),
            body: request["body"].as_str().unwrap().as_bytes(),
            op_id: request["op_id"].as_str().unwrap(),
        };
        let actual = verify_possession(token, &pk, &r, T0 + 30)
            .as_ref()
            .map_or_else(err_name, |_| "ok");
        assert_eq!(actual, case["expect"].as_str().unwrap(), "{}", case["name"]);
    }
    for case in http["rejected"].as_array().unwrap() {
        assert!(matches!(
            destination(case),
            Err(VerifyError::InvalidClaims(_))
        ));
    }

    let mask = load("integrity.json");
    let version = |item: &Value| u32::try_from(item["version"].as_u64().unwrap()).unwrap();
    let bits = |item: &Value| u32::try_from(item["mask"].as_u64().unwrap()).unwrap();
    let known = mask["flags"].as_array().unwrap();
    assert_eq!(known.len(), IntegrityFlag::ALL.len());
    for (item, flag) in known.iter().zip(IntegrityFlag::ALL) {
        assert_eq!(item, &json!({"name": flag.name(), "bit": flag.bit()}));
    }
    for case in mask["cases"].as_array().unwrap() {
        let decoded = IntegrityMask::decode(version(&mask), bits(case)).unwrap();
        let flags = decoded.flags();
        assert_eq!(
            json!(flags.iter().map(|f| f.name()).collect::<Vec<_>>()),
            case["flags"]
        );
        assert_eq!(decoded.is_clean(), case["clean"].as_bool().unwrap());
        assert_eq!(IntegrityMask::from_flags(&flags).bits(), bits(case));
    }
    for case in mask["rejected"].as_array().unwrap() {
        let detail = u32::try_from(case["detail"].as_u64().unwrap()).unwrap();
        let expected = match case["error"].as_str().unwrap() {
            "UnsupportedVersion" => MaskError::UnsupportedVersion(detail),
            "UnknownBits" => MaskError::UnknownBits(detail),
            other => panic!("error de máscara desconocido: {other}"),
        };
        assert_eq!(
            IntegrityMask::decode(version(case), bits(case)),
            Err(expected)
        );
    }
}

#[test]
fn vector_files_verify_independently() {
    let keys = load("keys.json");
    let trust = consumer_trust(&keys);
    assert_eq!(keys["test_only"], json!(true));

    // Conjunto de claves: rollback y firma ajena se rechazan.
    let root = hex_pk(keys["root"]["pk_hex"].as_str().unwrap());
    let mut t2 = consumer_trust(&keys);
    assert!(
        t2.apply_keyset(keys["keyset_rollback_token"].as_str().unwrap(), &root, T0)
            .is_err()
    );
    assert_eq!(
        t2.apply_keyset(
            keys["keyset_signed_by_service_key_token"].as_str().unwrap(),
            &root,
            T0
        ),
        Err(VerifyError::BadSignature)
    );
    assert_eq!(trust.serial(), 7);

    // Forma canonica.
    let c = load("canonical.json");
    for case in c["cases"].as_array().unwrap() {
        let bytes = canon::to_vec(&case["input"]).unwrap();
        assert_eq!(
            String::from_utf8(bytes.clone()).unwrap(),
            case["canonical"].as_str().unwrap()
        );
        assert_eq!(canon::sha256_hex(&bytes), case["sha256"].as_str().unwrap());
    }
    for r in c["rejected"].as_array().unwrap() {
        assert!(
            canon::from_canonical(r["json"].as_str().unwrap().as_bytes()).is_err(),
            "{}",
            r["why"]
        );
    }

    // Revocacion.
    let rv = load("revocation.json");
    let list = verify_revocation(rv["token"].as_str().unwrap(), &trust, T0).unwrap();
    assert_eq!(list.rev_epoch, 3);
    assert_eq!(
        verify_revocation(rv["tampered_token"].as_str().unwrap(), &trust, T0),
        Err(VerifyError::BadSignature)
    );
    assert!(matches!(
        verify_revocation(
            rv["signed_by_unknown_key_token"].as_str().unwrap(),
            &trust,
            T0
        ),
        Err(VerifyError::UnknownKey(_))
    ));

    // Licencias.
    for case in load("licenses.json")["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let revl = case["revocation_list"]
            .as_str()
            .map(|t| verify_revocation(t, &trust, T0).unwrap());
        let env = EvalEnv {
            now: case["now"].as_i64().unwrap(),
            server_time_hint: case["server_time_hint"].as_i64(),
            last_seen_time: case["last_seen_time"].as_i64(),
            app_version: case["app_version"].as_str(),
            build_id: case["build_id"].as_str(),
            revocations: revl.as_ref(),
        };
        let got = evaluate_token(case["token"].as_str().unwrap(), &trust, &env);
        let (want, days) = state_of(&case["expect"]);
        assert_eq!(got.name(), want, "licencia {name}");
        if let LicenseState::ExpiringSoon { days_left } = got {
            assert_eq!(Some(days_left), days, "dias de {name}");
        }
    }

    // Tickets.
    let tk = load("tickets.json");
    for case in tk["verify"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let got = verify_ticket(
            case["token"].as_str().unwrap(),
            &trust,
            case["now"].as_i64().unwrap(),
        );
        match (case["expect"].as_str().unwrap(), got) {
            ("ok", Ok(_)) => {}
            (want, Err(e)) => assert_eq!(err_name(&e), want, "ticket {name}"),
            (want, Ok(_)) => panic!("ticket {name}: se esperaba {want}"),
        }
    }
    for sc in tk["lifecycle"].as_array().unwrap() {
        let t = verify_ticket(sc["ticket"].as_str().unwrap(), &trust, T0).unwrap();
        let mut rec = TicketRecord::new(&t);
        for (i, s) in sc["steps"].as_array().unwrap().iter().enumerate() {
            let (op_id, d, now) = (
                s["op_id"].as_str().unwrap(),
                s["did"].as_str().unwrap(),
                s["now"].as_i64().unwrap(),
            );
            let ctx = format!("{} paso {i}", sc["name"]);
            let (res, tick_refund): (Result<_, TicketError>, _) = match s["op"].as_str().unwrap() {
                "activate" => (rec.activate(op_id, d, now), None),
                "complete" => (rec.complete(op_id, d, now), None),
                "void" => (rec.void(s["verified"].as_bool().unwrap(), d, now), None),
                "tick" => (
                    Ok(ferimenty_licensing::lifecycle::Outcome {
                        replayed: false,
                        refund: None,
                        state: rec.state.clone(),
                    }),
                    rec.tick(now),
                ),
                op => panic!("op {op}"),
            };
            let expect = s["expect"].as_str().unwrap();
            let refund = match &res {
                Ok(o) => {
                    let got = if o.replayed { "replayed" } else { "ok" };
                    assert_eq!(got, expect, "{ctx}");
                    o.refund.clone().or(tick_refund)
                }
                Err(e) => {
                    let n = match e {
                        TicketError::WrongDevice => "WrongDevice",
                        TicketError::AlreadyConsumed => "AlreadyConsumed",
                        TicketError::Expired { .. } => "Expired",
                        TicketError::NotActivated => "NotActivated",
                        TicketError::AlreadyClosed => "AlreadyClosed",
                        TicketError::Terminal(_) => "Terminal",
                        TicketError::NotVerifiable => "NotVerifiable",
                    };
                    assert_eq!(n, expect, "{ctx}");
                    match e {
                        TicketError::Expired { refund } => refund.clone(),
                        _ => None,
                    }
                }
            };
            let want = s["refund"].as_object().map(|r| {
                (
                    r["fuente"].as_str().unwrap().to_string(),
                    r["periodo"].as_str().unwrap().to_string(),
                    r["cantidad"].as_u64().unwrap() as u32,
                )
            });
            let got = refund.map(|r| {
                (
                    serde_json::to_value(r.fuente)
                        .unwrap()
                        .as_str()
                        .unwrap()
                        .to_string(),
                    r.periodo,
                    r.cantidad,
                )
            });
            assert_eq!(got, want, "reposicion {ctx}");
        }
    }

    // Prueba de posesion.
    let p = &tk["possession"];
    for c in p["cases"].as_array().unwrap() {
        let pk = hex_pk(
            c["device_pk_hex"]
                .as_str()
                .unwrap_or(p["device_pk_hex"].as_str().unwrap()),
        );
        let r = &p["request"];
        let body = c["body"].as_str().unwrap_or(r["body"].as_str().unwrap());
        let exp = Expected {
            method: c["method"]
                .as_str()
                .unwrap_or(r["method"].as_str().unwrap()),
            dest: c["dest"].as_str().unwrap_or(r["dest"].as_str().unwrap()),
            body: body.as_bytes(),
            op_id: c["op_id"].as_str().unwrap_or(r["op_id"].as_str().unwrap()),
        };
        let got = verify_possession(
            p["token"].as_str().unwrap(),
            &pk,
            &exp,
            c["now"].as_i64().unwrap(),
        );
        match (c["expect"].as_str().unwrap(), got) {
            ("ok", Ok(_)) => {}
            (want, Err(e)) => assert_eq!(err_name(&e), want, "posesion {}", c["name"]),
            (want, Ok(_)) => panic!("posesion {}: se esperaba {want}", c["name"]),
        }
    }

    // Cuotas.
    for sc in load("quota.json")["scenarios"].as_array().unwrap() {
        let rights: Rights = serde_json::from_value(sc["rights"].clone()).unwrap();
        let mut ledger = Ledger::new();
        for (i, s) in sc["steps"].as_array().unwrap().iter().enumerate() {
            let ctx = format!("{} paso {i}", sc["name"]);
            match s["op"].as_str().unwrap() {
                "grant" => ledger
                    .append(LedgerEvent::Grant(
                        serde_json::from_value(s["grant"].clone()).unwrap(),
                    ))
                    .unwrap(),
                "refund" => ledger
                    .record_refund(
                        s["tid"].as_str().unwrap(),
                        s["at"].as_i64().unwrap(),
                        serde_json::from_value(s["cause"].clone()).unwrap(),
                    )
                    .unwrap(),
                "decide" => {
                    let req: Request = serde_json::from_value(s["request"].clone()).unwrap();
                    let now = s["now"].as_i64().unwrap();
                    let want: Decision = serde_json::from_value(s["expect"].clone()).unwrap();
                    let got = decide(&ledger, &rights, &req, now);
                    assert_eq!(got, want, "{ctx}");
                    if let Decision::Allow {
                        reserve,
                        replayed: false,
                    } = got
                    {
                        ledger.record(&req, reserve, now).unwrap();
                    }
                }
                op => panic!("op {op}"),
            }
        }
    }
}

#[test]
fn golden_hash_of_canonical_license() {
    let l = free_license("svc-2026-11", T0);
    let bytes = canon::to_vec(&serde_json::to_value(&l).unwrap()).unwrap();
    assert_eq!(
        canon::sha256_hex(&bytes),
        GOLDEN_FREE_LICENSE_SHA256,
        "la codificacion canonica cambio: rompe la compatibilidad"
    );
    // y round-trip por firma
    let tok = seal_license(&l, &test_sk("svc-2026-11")).unwrap();
    assert_eq!(verify_license(&tok, &trust(), T0).unwrap(), l);
    let t = ticket("svc-2026-11", T0);
    let tt = seal_ticket(&t, &test_sk("svc-2026-11")).unwrap();
    assert_eq!(verify_ticket(&tt, &trust(), T0).unwrap(), t);
    let _ = (None::<Ticket>, ROOT_KID);
}

const GOLDEN_FREE_LICENSE_SHA256: &str =
    "e36547df467bf6f1b8520006ba3e93bdd1f46f644ce7922d7d936ccbe6dcd5ed";
