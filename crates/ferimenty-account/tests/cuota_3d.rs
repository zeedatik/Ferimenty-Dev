//! Cupo de videos 3D: gratis 1 por día UTC (también sin licencia), premium solo con licencia firmada vigente.
//! Las claves de firma de estas pruebas existen solo aquí.

use async_trait::async_trait;
use ed25519_dalek::SigningKey;
use ferimenty_account::identity::Identity;
use ferimenty_account::state::{Saved, Store};
use ferimenty_account::{AccountHandle, AccountService, AccountSettings, BrowserOpener, FnClock};
use ferimenty_domain::{FerimentyError, ProjectId};
use ferimenty_licensing::keys::{KeyStatus, TrustStore};
use ferimenty_licensing::license::{Lease, LeaseSource, License, seal_license};
use ferimenty_licensing::possession::device_id;
use ferimenty_licensing::types::{Effort, Plan, SubjectKind};
use ferimenty_ports::VideoQuota;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};

const NOW: i64 = 1_795_176_000;
const DAY: i64 = 86_400;
const INSTALL: &str = "0123456789abcdef0123456789abcdef";
const DEVICE_SEED: [u8; 32] = [7; 32];
const SERVER_SEED: [u8; 32] = [9; 32];

struct NoBrowser;
#[async_trait]
impl BrowserOpener for NoBrowser {
    async fn open(&self, _: &str) -> bool {
        false
    }
}

struct Instance {
    quota: AccountHandle,
    clock: Arc<AtomicI64>,
}

/// Un proceso más sobre la misma carpeta de datos.
fn open(dir: &Path) -> Instance {
    let mut trust = TrustStore::new();
    trust.insert(
        "test",
        SigningKey::from_bytes(&SERVER_SEED).verifying_key(),
        KeyStatus::Active,
    );
    let clock = Arc::new(AtomicI64::new(NOW));
    let time = clock.clone();
    let service = AccountService::new(
        AccountSettings {
            origin: "https://ferimenty.com".into(),
            enabled: false,
            trust,
            root: None,
            keys_ready: true,
            build_id: "test".into(),
            auto_poll: false,
        },
        dir,
        Arc::new(FnClock(Arc::new(move || time.load(Ordering::SeqCst)))),
        Arc::new(NoBrowser),
        Arc::new(|| false),
    )
    .unwrap();
    Instance {
        quota: AccountHandle(service),
        clock,
    }
}

fn data_dir() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let account = dir.path().join("cuenta");
    std::fs::create_dir_all(&account).unwrap();
    let seed: String = DEVICE_SEED.iter().map(|b| format!("{b:02x}")).collect();
    std::fs::write(
        account.join("identidad.json"),
        format!(r#"{{"install_id":"{INSTALL}","semilla_ed25519":"{seed}"}}"#),
    )
    .unwrap();
    dir
}

fn license(signer: [u8; 32], until: i64) -> String {
    let device = Identity::from_seed(INSTALL.into(), DEVICE_SEED);
    seal_license(
        &License {
            ver: 1,
            iss: ferimenty_licensing::ISSUER.into(),
            sub: "persona".into(),
            sub_tipo: SubjectKind::Cuenta,
            jti: "lic-1".into(),
            kid: "test".into(),
            cnf: device_id(&device.verifying()),
            plan: Plan::Premium,
            esfuerzo_max: Effort::Medium,
            premium_hasta: Some(until),
            tope_dia: None,
            regen_por_video: None,
            zona: "UTC".into(),
            iat: NOW - 60,
            exp: until,
            bundle_min: 1,
            rev_epoch: 0,
            min_version: "0.0.0".into(),
            lease: Some(Lease {
                fuente: LeaseSource::Suscripcion,
                fuente_hasta: until,
                gracia_dias: 0,
                generacion_offline: false,
                adaptable: false,
                bundle_max: 1,
                llave_sellada_sha256: "a".repeat(64),
                cnf_cifrado: "b".repeat(64),
            }),
        },
        &SigningKey::from_bytes(&signer),
    )
    .unwrap()
}

fn give_license(dir: &Path, token: String) {
    let store = Store::new(dir);
    let mut saved = store.load();
    saved.licencia = Some(token);
    saved.vinculada = true;
    store.save(&saved).unwrap();
}

fn id(name: &str) -> ProjectId {
    ProjectId::new(name)
}

async fn exhausted(q: &AccountHandle, project: &str) -> bool {
    matches!(
        q.reserve_3d(&id(project)).await,
        Err(FerimentyError::QuotaExceeded(_))
    )
}

#[tokio::test]
async fn free_has_one_a_day_without_any_license_and_reassembly_is_not_counted() {
    let dir = data_dir();
    let i = open(dir.path());
    let q = &i.quota;
    assert_eq!(q.quota_3d(None).await.limit, Some(1));
    q.reserve_3d(&id("uno")).await.unwrap();
    q.finish_3d(&id("uno"), true).await;
    q.reserve_3d(&id("uno")).await.unwrap();
    let status = q.quota_3d(None).await;
    assert_eq!((status.used, status.allowed), (1, false));
    assert!(q.quota_3d(Some(&id("uno"))).await.allowed);
    let Err(FerimentyError::QuotaExceeded(message)) = q.reserve_3d(&id("dos")).await else {
        panic!("el segundo proyecto del día debe rechazarse");
    };
    for part in ["video 3D gratis", "use_3d=false", "premium", "UTC"] {
        assert!(message.contains(part), "{message}");
    }
    i.clock.store(NOW + DAY, Ordering::SeqCst);
    q.reserve_3d(&id("dos")).await.unwrap();
    // El proyecto terminado ayer sigue sin contar.
    q.reserve_3d(&id("uno")).await.unwrap();
    assert!(exhausted(q, "tres").await);
}

#[tokio::test]
async fn a_signed_current_premium_license_has_no_cap() {
    let dir = data_dir();
    give_license(dir.path(), license(SERVER_SEED, NOW + 20 * DAY));
    let q = open(dir.path()).quota;
    for n in ["a", "b", "c", "d"] {
        q.reserve_3d(&id(n)).await.unwrap();
        q.finish_3d(&id(n), true).await;
    }
    let status = q.quota_3d(None).await;
    assert_eq!((status.limit, status.used, status.allowed), (None, 0, true));
}

#[tokio::test]
async fn expired_foreign_key_copied_device_or_unsigned_licenses_follow_the_free_rule() {
    let valid = license(SERVER_SEED, NOW + 20 * DAY);
    let mut tampered = valid.clone();
    tampered.pop();
    for (what, token) in [
        ("vencida", license(SERVER_SEED, NOW - 10)),
        ("otra clave", license([3; 32], NOW + 20 * DAY)),
        ("firma alterada", tampered),
        ("texto", "premium".into()),
    ] {
        let dir = data_dir();
        give_license(dir.path(), token);
        let q = open(dir.path()).quota;
        assert_eq!(q.quota_3d(None).await.limit, Some(1), "{what}");
        q.reserve_3d(&id("a")).await.unwrap();
        assert!(exhausted(&q, "b").await, "{what}");
    }
    // Una licencia válida copiada a otra instalación tampoco vale.
    let dir = tempfile::tempdir().unwrap();
    give_license(dir.path(), valid);
    assert_eq!(open(dir.path()).quota.quota_3d(None).await.limit, Some(1));
}

#[tokio::test]
async fn failure_gives_the_slot_back_but_never_after_a_finished_video() {
    let dir = data_dir();
    let q = open(dir.path()).quota;
    q.reserve_3d(&id("a")).await.unwrap();
    q.finish_3d(&id("a"), false).await;
    assert_eq!(q.quota_3d(None).await.used, 0);
    q.reserve_3d(&id("b")).await.unwrap();
    q.finish_3d(&id("b"), true).await;
    q.reserve_3d(&id("b")).await.unwrap();
    q.finish_3d(&id("b"), false).await;
    assert_eq!(q.quota_3d(None).await.used, 1);
    assert!(exhausted(&q, "c").await);
}

#[tokio::test]
async fn a_crash_mid_assembly_spends_the_day_but_that_project_can_retry() {
    let dir = data_dir();
    // El proceso muere con la reserva hecha: nunca llega `finish_3d`.
    open(dir.path()).quota.reserve_3d(&id("a")).await.unwrap();
    let q = open(dir.path()).quota;
    assert_eq!(q.quota_3d(None).await.used, 1);
    assert!(exhausted(&q, "b").await);
    q.reserve_3d(&id("a")).await.unwrap();
    q.finish_3d(&id("a"), true).await;
    assert_eq!(q.quota_3d(None).await.used, 1);
}

#[tokio::test]
async fn a_clock_moved_back_grants_nothing() {
    let dir = data_dir();
    let i = open(dir.path());
    i.quota.reserve_3d(&id("a")).await.unwrap();
    i.quota.finish_3d(&id("a"), true).await;
    i.clock.store(NOW - 3 * DAY, Ordering::SeqCst);
    assert!(exhausted(&i.quota, "b").await);
    // Y con el reloj manipulado una licencia premium deja de dar premium.
    give_license(dir.path(), license(SERVER_SEED, NOW + 20 * DAY));
    assert_eq!(i.quota.quota_3d(None).await.limit, Some(1));
    assert!(exhausted(&i.quota, "b").await);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn simultaneous_processes_cannot_take_two() {
    let dir = data_dir();
    // Todas cargan el estado antes de que nadie reserve.
    let instances: Vec<_> = (0..8).map(|_| open(dir.path()).quota).collect();
    let tasks: Vec<_> = instances
        .into_iter()
        .enumerate()
        .map(|(n, q)| {
            tokio::spawn(async move { q.reserve_3d(&id(&format!("p{n}"))).await.is_ok() })
        })
        .collect();
    let mut won = 0;
    for task in tasks {
        won += usize::from(task.await.unwrap());
    }
    assert_eq!(won, 1);
}

#[tokio::test]
async fn another_process_license_tokens_and_ledger_survive_and_the_slot_is_not_erased() {
    let dir = data_dir();
    let first = open(dir.path()).quota;
    let stale = open(dir.path()).quota;
    first.reserve_3d(&id("a")).await.unwrap();
    // La escritura normal de la cuota de videos de una instancia con memoria vieja no borra el cupo 3D.
    stale.reserve_video(&id("x")).await.unwrap();
    assert!(exhausted(&stale, "b").await);
    // Otro proceso vincula la cuenta: la transacción 3D parte del disco y no la pisa.
    let store = Store::new(dir.path());
    let mut saved = store.load();
    saved.licencia = Some(license(SERVER_SEED, NOW + 20 * DAY));
    saved.token_actualizacion = Some("token".into());
    store.save(&saved).unwrap();
    first.reserve_3d(&id("b")).await.unwrap();
    let after = store.load();
    assert_eq!(after.licencia, saved.licencia);
    assert_eq!(after.token_actualizacion.as_deref(), Some("token"));
    assert_eq!(after.libro, saved.libro);
    assert_eq!(after.tres_d.len(), 2);
}

#[tokio::test]
async fn old_state_files_are_still_read() {
    let dir = data_dir();
    std::fs::write(
        dir.path().join("cuenta/estado.json"),
        r#"{"decidido":true,"usuario":"ana"}"#,
    )
    .unwrap();
    let old = Store::new(dir.path()).load();
    assert_eq!(old.usuario.as_deref(), Some("ana"));
    assert_eq!(old.tres_d, Saved::default().tres_d);
    let q = open(dir.path()).quota;
    q.reserve_3d(&id("a")).await.unwrap();
    assert_eq!(
        Store::new(dir.path()).load().usuario.as_deref(),
        Some("ana")
    );
    // Un estado dañado no se sobrescribe: se niega el 3D.
    std::fs::write(dir.path().join("cuenta/estado.json"), "{roto").unwrap();
    assert!(q.reserve_3d(&id("b")).await.is_err());
    assert!(q.quota_3d(None).await.resets_at.is_empty());
}
