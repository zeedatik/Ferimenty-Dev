//! Demo ejecutable: `cargo run -p ferimenty-licensing --example demo`.
//!
//! Genera CLAVES DE PRUEBA (derivadas de etiquetas publicas, nunca secretas), emite y verifica una
//! licencia FRL1 y un ticket FTK1, recorre el ciclo del ticket y pide una decision de cuota.

use ed25519_dalek::SigningKey;
use ferimenty_licensing::eval::{EvalEnv, entitlements, evaluate_token, evaluate_verified};
use ferimenty_licensing::keys::{
    KeyDesc, KeySetDoc, KeySetStatus, ROOT_KID, TrustStore, seal_keyset,
};
use ferimenty_licensing::license::{License, seal_license, verify_license};
use ferimenty_licensing::lifecycle::TicketRecord;
use ferimenty_licensing::possession::device_id;
use ferimenty_licensing::quota::{Decision, Ledger, Request, Rights, decide};
use ferimenty_licensing::ticket::{Reserva, Ticket, seal_ticket, verify_ticket};
use ferimenty_licensing::types::{Effort, Mode, Plan, ReserveSource, SubjectKind, TicketKind};
use sha2::{Digest, Sha256};

/// Clave de PRUEBA a partir de una etiqueta. En produccion la raiz es offline y las de servicio, del HSM/KMS.
fn test_key(label: &str) -> SigningKey {
    let seed: [u8; 32] = Sha256::digest(format!("FERIMENTY DEMO TEST ONLY :: {label}")).into();
    SigningKey::from_bytes(&seed)
}

fn main() {
    // El tiempo es un parametro: el demo fija un "ahora" (2026-11-20T12:00:00Z).
    let now: i64 = 1_795_132_800 + 12 * 3600;
    let root = test_key(ROOT_KID);
    let svc = test_key("svc-demo-1");
    let device = test_key("device-demo");
    let did = device_id(&device.verifying_key());

    // 1) La raiz firma el conjunto de claves de servicio; el cliente solo embebe la clave publica raiz.
    let set = KeySetDoc::new(
        1,
        now,
        vec![KeyDesc {
            kid: "svc-demo-1".into(),
            pk: hex::encode(svc.verifying_key().as_bytes()),
            status: KeySetStatus::Active,
            verify_until: None,
        }],
    );
    let set_token = seal_keyset(&set, &root).unwrap();
    let mut trust = TrustStore::root_only(root.verifying_key());
    trust
        .apply_keyset(&set_token, &root.verifying_key(), now)
        .unwrap();
    println!(
        "conjunto de claves FKS1 ({} bytes) aceptado, serial {}",
        set_token.len(),
        trust.serial()
    );

    // 2) El servidor emite una licencia gratis anonima por instalacion (48 h).
    let lic = License {
        ver: 1,
        iss: "ferimenty-cloud".into(),
        sub: "inst-demo-0001".into(),
        sub_tipo: SubjectKind::Instalacion,
        jti: "lic-demo-0001".into(),
        kid: "svc-demo-1".into(),
        cnf: did.clone(),
        plan: Plan::Gratis,
        esfuerzo_max: Effort::Medium,
        premium_hasta: None,
        tope_dia: Some(4),
        regen_por_video: Some(6),
        zona: "America/Mexico_City".into(),
        iat: now,
        exp: now + 48 * 3600,
        bundle_min: 1,
        rev_epoch: 0,
        min_version: "0.1.0".into(),
        lease: None,
    };
    let token = seal_license(&lic, &svc).unwrap();
    println!("\nFRL1: {}...", &token[..72]);

    // 3) El cliente la verifica sin red (verify_strict) y evalua su estado.
    let verified = verify_license(&token, &trust, now).unwrap();
    let mut env = EvalEnv::at(now + 3600);
    env.app_version = Some("0.1.0");
    for (label, t) in [("+1 h", 3600), ("+60 h", 60 * 3600), ("+80 h", 80 * 3600)] {
        env.now = now + t;
        let st = evaluate_token(&token, &trust, &env);
        println!(
            "estado a {label}: {st:?}  derechos: {:?}",
            entitlements(&verified, &evaluate_verified(&verified, &env)).quota_model
        );
    }

    // 4) Cuota: el servidor decide con el ledger y emite un ticket FTK1 para ese dispositivo.
    let mut ledger = Ledger::new();
    let req = Request {
        request_id: "req-1".into(),
        tid: "tkt-demo-1".into(),
        kind: TicketKind::Video,
        parent_tid: None,
        effort: Effort::Medium,
        mode: Mode::Local,
    };
    let Decision::Allow { reserve, .. } = decide(&ledger, &Rights::free(), &req, now) else {
        panic!("deberia haber cupo")
    };
    ledger.record(&req, reserve.clone(), now).unwrap();
    println!("\ncuota: {reserve:?}");

    let ticket = Ticket {
        ver: 1,
        iss: "ferimenty-cloud".into(),
        kid: "svc-demo-1".into(),
        tid: req.tid.clone(),
        sub: lic.sub.clone(),
        sub_tipo: lic.sub_tipo,
        did: did.clone(),
        tipo: TicketKind::Video,
        esfuerzo: Effort::Medium,
        modo: Mode::Local,
        proyecto_ref: hex::encode(Sha256::digest(b"proyecto-demo")),
        parent_tid: None,
        nonce: hex::encode([7u8; 16]),
        idx_ledger: 1,
        emitido: now,
        activar_hasta: now + 900,
        min_version: "0.1.0".into(),
        rev_epoch: 0,
        reserva: Reserva {
            fuente: ReserveSource::Dia,
            periodo: ferimenty_licensing::time::day_string(reserve.day),
            cantidad: reserve.units,
            grant_id: None,
        },
    };
    let ttoken = seal_ticket(&ticket, &svc).unwrap();
    println!("FTK1: {}...", &ttoken[..72]);

    // 5) Ciclo del ticket: un solo consumo; reintentar la misma operacion no descuenta otra vez.
    let t = verify_ticket(&ttoken, &trust, now).unwrap();
    let mut rec = TicketRecord::new(&t);
    println!(
        "activar op-1: {:?}",
        rec.activate("op-1", &did, now + 30).map(|o| o.replayed)
    );
    println!(
        "activar op-1 (reintento): {:?}",
        rec.activate("op-1", &did, now + 31).map(|o| o.replayed)
    );
    println!(
        "activar op-2: {:?}",
        rec.activate("op-2", &did, now + 32).map(|o| o.replayed)
    );
    println!(
        "completar op-3: {:?}",
        rec.complete("op-3", &did, now + 600).map(|o| o.state)
    );
}
