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

pub struct Fixture {
    pub cloud: Cloud,
    pub clock: Arc<TestClock>,
    pub mail: Arc<TestMail>,
    pub store: Arc<MemoryStore>,
}

impl Fixture {
    pub fn new(configure: impl FnOnce(&mut CloudConfig)) -> Self {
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
            payments: Arc::new(DisabledPayments),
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
