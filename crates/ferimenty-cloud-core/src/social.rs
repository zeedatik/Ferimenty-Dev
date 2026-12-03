//! Solicitudes verificadas por un administrador y días activados por el titular.
use crate::Cloud;
use crate::auth::SessionCtx;
use crate::error::{ApiError, Code};
use crate::ports::{Mail, MailKind};
use crate::records::{Account, SocialClaim, SocialPeriod, SocialState, Subscription};
use crate::store::{self, Cond, Sort, StoreError};
use crate::time::rfc3339;
use crate::util::{hmac_hex, random_hex};
use ferimenty_licensing::time::SECS_PER_DAY;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_NETWORKS: usize = 12;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SocialNetwork {
    pub id: String,
    pub nombre: String,
    pub url: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SocialSubmission {
    pub red: String,
    pub usuario: String,
}

#[derive(Serialize)]
pub struct SocialWallet {
    pub redes: Vec<SocialNetwork>,
    pub cupones: Vec<SocialCoupon>,
    pub premium_desde: Option<String>,
    pub premium_hasta: Option<String>,
}

#[derive(Serialize)]
pub struct SocialCoupon {
    pub id: String,
    pub red: String,
    pub nombre: String,
    pub usuario: String,
    pub estado: SocialState,
    pub dias: u8,
}

impl From<SocialClaim> for SocialCoupon {
    fn from(c: SocialClaim) -> Self {
        Self {
            id: c.id,
            red: c.red,
            nombre: c.nombre,
            usuario: c.usuario,
            estado: c.estado,
            dias: 1,
        }
    }
}

fn conflict() -> ApiError {
    ApiError::new(Code::OperacionDistinta)
}

fn mutation_error(e: StoreError) -> ApiError {
    if e.is_duplicate() || e.is_conflict() {
        conflict()
    } else {
        e.into()
    }
}

fn require_admin(s: &SessionCtx) -> Result<(), ApiError> {
    if s.rol == "admin" {
        Ok(())
    } else {
        Err(ApiError::new(Code::Prohibido))
    }
}

impl Cloud {
    async fn social_wallet(&self, account: &str) -> Result<SocialWallet, ApiError> {
        let claims = store::find::<SocialClaim>(
            self.store.as_ref(),
            &[Cond::eq("cuenta_id", account)],
            None,
            1000,
        )
        .await?;
        let period = store::load::<SocialPeriod>(self.store.as_ref(), account)
            .await?
            .filter(|p| p.hasta > self.now());
        Ok(SocialWallet {
            redes: self.cfg.social_networks.clone(),
            cupones: claims.into_iter().map(SocialCoupon::from).collect(),
            premium_desde: period.as_ref().map(|p| rfc3339(p.desde)),
            premium_hasta: period.map(|p| rfc3339(p.hasta)),
        })
    }

    pub async fn my_social_wallet(&self, s: &SessionCtx) -> Result<SocialWallet, ApiError> {
        self.hit_subject("social_wallet", &s.cuenta_id, self.cfg.rates.web_cuenta)
            .await?;
        self.social_wallet(&s.cuenta_id).await
    }

    pub async fn submit_social(
        &self,
        s: &SessionCtx,
        submissions: Vec<SocialSubmission>,
    ) -> Result<SocialWallet, ApiError> {
        self.hit_subject(
            "social_submit",
            &s.cuenta_id,
            self.cfg.rates.web_cuenta_escritura,
        )
        .await?;
        let invalid = || ApiError::new(Code::Validacion);
        if submissions.is_empty() || submissions.len() > MAX_NETWORKS {
            return Err(invalid());
        }
        let mut used = BTreeSet::new();
        let store = self.store.as_ref();
        // La revisión y el canje no dependen de que la red permanezca en el catálogo.
        let existing = store::find::<SocialClaim>(
            store,
            &[Cond::eq("cuenta_id", s.cuenta_id.as_str())],
            None,
            1000,
        )
        .await?;
        let mut ops = Vec::new();
        for SocialSubmission { red, usuario } in submissions {
            let net = self
                .cfg
                .social_networks
                .iter()
                .find(|n| n.id == red)
                .ok_or_else(invalid)?;
            let handle = usuario.trim().trim_start_matches('@');
            if !used.insert(red.clone())
                || !(1..=80).contains(&handle.chars().count())
                || !handle
                    .chars()
                    .all(|c| c.is_alphanumeric() || matches!(c, '.' | '_' | '-'))
            {
                return Err(invalid());
            }
            if let Some(old) = existing.iter().find(|c| c.red == red) {
                if old.estado != SocialState::Rechazado {
                    if old.usuario == handle {
                        continue;
                    }
                    return Err(conflict());
                }
                let mut updated = old.clone();
                updated.usuario = handle.into();
                updated.estado = SocialState::Pendiente;
                updated.solicitado_en = self.now();
                ops.push(store::put(&updated));
            } else {
                let claim = SocialClaim {
                    id: random_hex(self.rng.as_ref(), 16),
                    cuenta_id: s.cuenta_id.clone(),
                    red: red.clone(),
                    nombre: net.nombre.clone(),
                    url: net.url.clone(),
                    usuario: handle.into(),
                    estado: SocialState::Pendiente,
                    solicitado_en: self.now(),
                    correo_pendiente_en: None,
                    v: 0,
                };
                ops.push(store::reserve(
                    &format!("social:{}:{red}", s.cuenta_id),
                    &claim.id,
                ));
                ops.push(store::ins(&claim));
            }
        }
        if !ops.is_empty() {
            self.commit_social(&s.cuenta_id, ops).await?;
        }
        self.social_wallet(&s.cuenta_id).await
    }

    pub async fn pending_social(&self, s: &SessionCtx) -> Result<Vec<SocialClaim>, ApiError> {
        require_admin(s)?;
        self.hit_subject("social_review", &s.cuenta_id, self.cfg.rates.web_cuenta)
            .await?;
        Ok(store::find(
            self.store.as_ref(),
            &[Cond::eq("estado", "pendiente")],
            Some(Sort {
                field: "solicitado_en",
                desc: false,
            }),
            100,
        )
        .await?)
    }

    pub async fn review_social(
        &self,
        s: &SessionCtx,
        id: &str,
        version: u64,
        approved: bool,
    ) -> Result<(), ApiError> {
        require_admin(s)?;
        self.hit_subject("social_decide", &s.cuenta_id, self.cfg.rates.web_cuenta)
            .await?;
        let store = self.store.as_ref();
        let mut claim = store::load::<SocialClaim>(store, id)
            .await?
            .ok_or_else(|| ApiError::new(Code::NoEncontrado))?;
        let next = if approved {
            SocialState::Disponible
        } else {
            SocialState::Rechazado
        };
        if claim.estado == next && claim.v == version.saturating_add(1) {
            return Ok(());
        }
        if claim.estado != SocialState::Pendiente || claim.v != version {
            return Err(conflict());
        }
        claim.estado = next;
        let mut ops = vec![];
        if approved {
            let key = self.keys.derive("social-handle");
            let handle = claim.usuario.to_lowercase();
            let digest = hmac_hex(&key, &[claim.red.as_bytes(), b":", handle.as_bytes()]);
            ops.push(store::reserve(
                &format!("social-handle:{digest}"),
                &claim.id,
            ));
            claim.correo_pendiente_en = Some(self.now());
        }
        ops.push(store::put(&claim));
        self.commit_social(&claim.cuenta_id, ops).await?;
        self.audit(
            if approved {
                "promo_social_aprobada"
            } else {
                "promo_social_rechazada"
            },
            &claim.cuenta_id,
            &[("cupón_id", &claim.id), ("revisor_id", &s.cuenta_id)],
        )
        .await;
        Ok(())
    }

    /// El envío se retoma tras reiniciar con la misma clave de idempotencia.
    pub async fn send_social_mail(&self, limit: usize) -> Result<(), ApiError> {
        let store = self.store.as_ref();
        let now = self.now();
        let due = store::find::<SocialClaim>(
            store,
            &[
                Cond::gt("correo_pendiente_en", 0),
                Cond::lte("correo_pendiente_en", now),
            ],
            Some(Sort {
                field: "correo_pendiente_en",
                desc: false,
            }),
            limit,
        )
        .await?;
        for mut claim in due {
            let account = store::load::<Account>(store, &claim.cuenta_id).await?;
            let failed = account.filter(|a| a.estado == "activa").is_some_and(|a| {
                self.mailer
                    .enqueue(Mail {
                        to: a.correo,
                        kind: MailKind::SocialCouponReady,
                        lang: "es",
                        vars: BTreeMap::from([
                            ("red".into(), claim.nombre.clone()),
                            (
                                "cuenta_url".into(),
                                format!("{}/cuenta/#h-promos", self.cfg.site_origin),
                            ),
                        ]),
                        idem: format!("social-ready:{}", claim.id),
                    })
                    .is_err()
            });
            claim.correo_pendiente_en = failed.then_some(now + 300);
            match store.transact(vec![store::put(&claim)]).await {
                Ok(()) => {}
                Err(e) if e.is_conflict() => {}
                Err(e) => return Err(e.into()),
            }
        }
        Ok(())
    }

    async fn commit_social(&self, account: &str, mut ops: Vec<store::Op>) -> Result<(), ApiError> {
        let store = self.store.as_ref();
        let owner = store::load::<Account>(store, account)
            .await?
            .filter(|a| a.estado == "activa")
            .ok_or_else(|| ApiError::new(Code::Prohibido))?;
        // Solo se comprueba la versión de la cuenta. Las escrituras llevan sus propias versiones.
        ops.push(store::Op::Assert {
            coll: "cuentas",
            id: owner.id,
            expect: store::Expect::Version(owner.v),
        });
        store.transact(ops).await.map_err(mutation_error)
    }

    pub async fn redeem_social(
        &self,
        s: &SessionCtx,
        ids: Vec<String>,
    ) -> Result<SocialWallet, ApiError> {
        self.hit_subject(
            "social_redeem",
            &s.cuenta_id,
            self.cfg.rates.web_cuenta_escritura,
        )
        .await?;
        let unique: BTreeSet<_> = ids.iter().collect();
        if ids.is_empty() || ids.len() > MAX_NETWORKS || unique.len() != ids.len() {
            return Err(ApiError::new(Code::Validacion));
        }
        let store = self.store.as_ref();
        let mut selected = Vec::new();
        for id in ids {
            let claim = store::load::<SocialClaim>(store, &id)
                .await?
                .filter(|c| c.cuenta_id == s.cuenta_id)
                .ok_or_else(|| ApiError::new(Code::NoEncontrado))?;
            selected.push(claim);
        }
        if selected.iter().all(|c| c.estado == SocialState::Canjeado) {
            return self.social_wallet(&s.cuenta_id).await;
        }
        if selected.iter().any(|c| c.estado != SocialState::Disponible) {
            return Err(conflict());
        }

        let now = self.now();
        let paid = store::load::<Subscription>(store, &s.cuenta_id).await?;
        let paid_until = crate::entitlements::entitlements(
            now,
            &crate::entitlements::EntitlementInput {
                subscription: paid.as_ref(),
                social: None,
                blocked: false,
                terminated_at: None,
                dispute_open: false,
            },
        )
        .premium_hasta_nominal
        .unwrap_or(now);
        let existing = store::load::<SocialPeriod>(store, &s.cuenta_id).await?;
        let base = existing.as_ref().filter(|p| p.hasta > now);
        let (start, end) = match base {
            Some(p) if paid_until > now && p.desde < paid_until => {
                (paid_until, paid_until + (p.hasta - p.desde.max(now)))
            }
            Some(p) => (p.desde, p.hasta),
            None => (paid_until, paid_until),
        };
        let period = SocialPeriod {
            cuenta_id: s.cuenta_id.clone(),
            desde: start,
            hasta: end + (selected.len() as i64) * SECS_PER_DAY,
            v: existing.as_ref().map_or(0, |p| p.v),
        };
        let mut ops: Vec<_> = selected
            .into_iter()
            .map(|mut c| {
                c.estado = SocialState::Canjeado;
                store::put(&c)
            })
            .collect();
        ops.push(if existing.is_some() {
            store::put(&period)
        } else {
            store::ins(&period)
        });
        self.commit_social(&s.cuenta_id, ops).await?;
        self.social_wallet(&s.cuenta_id).await
    }
}
