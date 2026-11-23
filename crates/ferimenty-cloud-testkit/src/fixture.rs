//! Fixtures con claves conocidas y correo en memoria. Solo para dependencias de prueba.

use crate::{MemoryStore, TestClock};
use async_trait::async_trait;
use ed25519_dalek::SigningKey;
use ferimenty_cloud_core::Cloud;
use ferimenty_cloud_core::config::CloudConfig;
use ferimenty_cloud_core::keys::ServiceKeys;
use ferimenty_cloud_core::legal::LegalCatalog;
use ferimenty_cloud_core::ports::{
    CheckoutRequest, CheckoutSession, Mail, MailError, Mailer, PaymentError, PaymentProvider,
    ProviderSubscription, Random,
};
use ferimenty_cloud_core::service::Deps;
use ferimenty_licensing::keys::{KeyDesc, KeySetDoc, KeySetStatus, seal_keyset};
use sha2::{Digest, Sha256};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

pub const NOW: i64 = 1_795_176_000;

#[derive(Default)]
pub struct TestMail(Mutex<Vec<Mail>>);

impl TestMail {
    pub fn take(&self) -> Vec<Mail> {
        std::mem::take(&mut *self.0.lock().unwrap())
    }
}

impl Mailer for TestMail {
    fn enqueue(&self, mail: Mail) -> Result<(), MailError> {
        self.0.lock().unwrap().push(mail);
        Ok(())
    }
}

#[derive(Default)]
struct TestRandom(AtomicU64);

impl Random for TestRandom {
    fn fill(&self, buffer: &mut [u8]) {
        for chunk in buffer.chunks_mut(32) {
            let value = self.0.fetch_add(1, Ordering::Relaxed);
            chunk.copy_from_slice(&Sha256::digest(value.to_le_bytes())[..chunk.len()]);
        }
    }
}

struct DisabledPayments;

#[async_trait]
impl PaymentProvider for DisabledPayments {
    fn name(&self) -> &'static str {
        "disabled_test"
    }

    async fn create_checkout(&self, _: CheckoutRequest) -> Result<CheckoutSession, PaymentError> {
        Err(PaymentError("cobro deshabilitado".into()))
    }

    async fn fetch_subscription(
        &self,
        _: &str,
    ) -> Result<Option<ProviderSubscription>, PaymentError> {
        Err(PaymentError("cobro deshabilitado".into()))
    }
}

/// Estado programable de [`FakePayments`].
#[derive(Default)]
struct FakeState {
    counter: u32,
    checkouts: Vec<CheckoutRequest>,
    subscription: Option<ProviderSubscription>,
    fail_checkout: bool,
    fail_fetch: bool,
    portals: Vec<String>,
    cancelled: Vec<String>,
}

/// Proveedor de cobro falso con el nombre de Stripe: el test fija la suscripción «remota» y el
/// núcleo la relee, igual que con el proveedor real.
#[derive(Default)]
pub struct FakePayments(Mutex<FakeState>);

impl FakePayments {
    pub fn set_subscription(&self, subscription: ProviderSubscription) {
        self.0.lock().unwrap().subscription = Some(subscription);
    }
    pub fn fail_checkout(&self, fail: bool) {
        self.0.lock().unwrap().fail_checkout = fail;
    }
    pub fn fail_fetch(&self, fail: bool) {
        self.0.lock().unwrap().fail_fetch = fail;
    }
    pub fn checkouts(&self) -> Vec<CheckoutRequest> {
        self.0.lock().unwrap().checkouts.clone()
    }
    pub fn cancelled(&self) -> Vec<String> {
        self.0.lock().unwrap().cancelled.clone()
    }
    pub fn portals(&self) -> Vec<String> {
        self.0.lock().unwrap().portals.clone()
    }
}

#[async_trait]
impl PaymentProvider for FakePayments {
    fn name(&self) -> &'static str {
        "stripe"
    }

    async fn create_checkout(&self, req: CheckoutRequest) -> Result<CheckoutSession, PaymentError> {
        let mut state = self.0.lock().unwrap();
        if state.fail_checkout {
            return Err(PaymentError("fallo simulado".into()));
        }
        state.counter += 1;
        let n = state.counter;
        state.checkouts.push(req);
        Ok(CheckoutSession {
            session_id: format!("cs_test_{n}"),
            url: format!("https://checkout.test/c/cs_test_{n}"),
            expira_en: NOW + 3_600,
        })
    }

    async fn fetch_subscription(
        &self,
        sub_ref: &str,
    ) -> Result<Option<ProviderSubscription>, PaymentError> {
        let state = self.0.lock().unwrap();
        if state.fail_fetch {
            return Err(PaymentError("fallo simulado".into()));
        }
        Ok(state.subscription.clone().filter(|s| s.sub_ref == sub_ref))
    }

    async fn create_portal(&self, customer_ref: &str) -> Result<String, PaymentError> {
        self.0.lock().unwrap().portals.push(customer_ref.into());
        Ok(format!("https://portal.test/p/{customer_ref}"))
    }

    async fn cancel_at_period_end(&self, sub_ref: &str) -> Result<(), PaymentError> {
        let mut state = self.0.lock().unwrap();
        state.cancelled.push(sub_ref.into());
        if let Some(s) = state.subscription.as_mut().filter(|s| s.sub_ref == sub_ref) {
            s.cancel_at_period_end = true;
        }
        Ok(())
    }
}

pub struct Fixture {
    pub cloud: Cloud,
    pub clock: Arc<TestClock>,
    pub mail: Arc<TestMail>,
    pub store: Arc<MemoryStore>,
}

impl Fixture {
    pub fn new(configure: impl FnOnce(&mut CloudConfig)) -> Self {
        Self::with_payments(Arc::new(DisabledPayments), configure)
    }

    pub fn with_payments(
        payments: Arc<dyn PaymentProvider>,
        configure: impl FnOnce(&mut CloudConfig),
    ) -> Self {
        let root = SigningKey::from_bytes(&[77; 32]);
        let service = SigningKey::from_bytes(&[78; 32]);
        let kid = "svc-test";
        let doc = KeySetDoc::new(
            1,
            NOW,
            vec![KeyDesc {
                kid: kid.into(),
                pk: hex::encode(service.verifying_key().as_bytes()),
                status: KeySetStatus::Active,
                verify_until: None,
            }],
        );
        let keys = ServiceKeys::new(
            root.verifying_key(),
            kid,
            service,
            &seal_keyset(&doc, &root).unwrap(),
            vec![79; 32],
            NOW,
        )
        .unwrap();
        let mut cfg = CloudConfig::for_tests();
        configure(&mut cfg);
        let store = Arc::new(MemoryStore::default());
        let clock = Arc::new(TestClock::new(NOW));
        let mail = Arc::new(TestMail::default());
        let cloud = Cloud::new(Deps {
            store: store.clone(),
            clock: clock.clone(),
            mailer: mail.clone(),
            rng: Arc::new(TestRandom::default()),
            payments,
            cfg,
            keys,
            legal: LegalCatalog::provisional(),
        });
        Self {
            cloud,
            clock,
            mail,
            store,
        }
    }
}
