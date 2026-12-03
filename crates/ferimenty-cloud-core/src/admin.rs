use crate::auth::{SessionCtx, normalize_email, valid_email, valid_username};
use crate::entitlements::{EntitlementInput, entitlements};
use crate::error::{ApiError, Code};
use crate::records::{Account, SocialPeriod, Subscription};
use crate::store::{self, Cond, Sort};
use crate::time::rfc3339;
use crate::{Cloud, util};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Serialize)]
pub struct AdminUser {
    pub id: String,
    pub usuario: String,
    pub correo: String,
    pub estado: String,
    pub creado_en: String,
    pub correo_verificado: bool,
    pub es_admin: bool,
    pub version: u64,
}

impl From<Account> for AdminUser {
    fn from(a: Account) -> Self {
        Self {
            id: a.id,
            usuario: a.usuario,
            correo: a.correo,
            estado: a.estado,
            creado_en: rfc3339(a.creado_en),
            correo_verificado: a.correo_verificado_en.is_some(),
            es_admin: a.rol == "admin",
            version: a.v,
        }
    }
}

#[derive(Serialize)]
pub struct AdminUsers {
    pub usuarios: Vec<AdminUser>,
    pub siguiente: Option<String>,
}

#[derive(Serialize, Default)]
pub struct AdminMetrics {
    pub registrados: usize,
    pub activos: usize,
    pub pendientes: usize,
    pub suspendidos: usize,
    pub cerrados: usize,
    pub premium_pagado: usize,
    pub premium_promocional: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdminUpdate {
    pub version: u64,
    pub estado: Option<AdminState>,
    pub usuario: Option<String>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AdminState {
    Activa,
    Suspendida,
}

const PAGE_SIZE: usize = 50;
const SCAN_SIZE: usize = 500;

impl Cloud {
    async fn admin_authorize(&self, s: &SessionCtx, write: bool) -> Result<(), ApiError> {
        if s.rol != "admin" {
            return Err(ApiError::new(Code::Prohibido));
        }
        self.hit_subject(
            if write {
                "admin_cuentas_escritura"
            } else {
                "admin_cuentas_lectura"
            },
            &s.cuenta_id,
            if write {
                self.cfg.rates.web_cuenta_escritura
            } else {
                self.cfg.rates.web_cuenta
            },
        )
        .await
    }

    pub async fn admin_users(
        &self,
        s: &SessionCtx,
        after: Option<&str>,
        search: Option<&str>,
    ) -> Result<AdminUsers, ApiError> {
        self.admin_authorize(s, false).await?;
        if after.is_some_and(|id| !util::is_hex(id, 24))
            || search.is_some_and(|text| text.len() > 254)
        {
            return Err(ApiError::validation());
        }
        let store = self.store.as_ref();
        let mut filter = Vec::new();
        if let Some(after) = after {
            filter.push(Cond::gt("id", after));
        }
        if let Some(term) = search.map(normalize_email).filter(|term| !term.is_empty()) {
            filter.push(if valid_email(&term) {
                Cond::eq("correo", term)
            } else {
                Cond::eq("usuario", term)
            });
        }
        let mut rows = store::find::<Account>(
            store,
            &filter,
            Some(Sort {
                field: "id",
                desc: false,
            }),
            PAGE_SIZE + 1,
        )
        .await?;
        let more = rows.len() > PAGE_SIZE;
        rows.truncate(PAGE_SIZE);
        let siguiente = if more {
            rows.last().map(|a| a.id.clone())
        } else {
            None
        };
        Ok(AdminUsers {
            usuarios: rows.into_iter().map(AdminUser::from).collect(),
            siguiente,
        })
    }

    pub async fn admin_metrics(&self, s: &SessionCtx) -> Result<AdminMetrics, ApiError> {
        self.admin_authorize(s, false).await?;
        let now = self.now();
        let mut metrics = AdminMetrics::default();
        let store = self.store.as_ref();
        let mut cursor = String::new();
        loop {
            let accounts = store::find::<Account>(
                store,
                &[Cond::gt("id", cursor.as_str())],
                Some(Sort {
                    field: "id",
                    desc: false,
                }),
                SCAN_SIZE,
            )
            .await?;
            if accounts.is_empty() {
                break;
            }
            let last = &accounts.last().expect("página no vacía").id;
            let window = [
                Cond::gt("cuenta_id", cursor.as_str()),
                Cond::lte("cuenta_id", last.as_str()),
            ];
            let subscriptions: BTreeMap<_, _> =
                store::find::<Subscription>(store, &window, None, SCAN_SIZE)
                    .await?
                    .into_iter()
                    .map(|sub| (sub.cuenta_id.clone(), sub))
                    .collect();
            let social: BTreeSet<_> = store::find::<SocialPeriod>(store, &window, None, SCAN_SIZE)
                .await?
                .into_iter()
                .filter(|p| p.desde <= now && now < p.hasta)
                .map(|p| p.cuenta_id)
                .collect();
            cursor.clone_from(last);
            for account in accounts {
                metrics.registrados += 1;
                match account.estado.as_str() {
                    "activa" => metrics.activos += 1,
                    "pendiente_verificacion" => metrics.pendientes += 1,
                    "suspendida" => metrics.suspendidos += 1,
                    "cerrada" => metrics.cerrados += 1,
                    _ => {}
                }
                if account.estado != "activa" {
                    continue;
                }
                let sub = subscriptions.get(&account.id);
                let rights = entitlements(
                    now,
                    &EntitlementInput {
                        subscription: sub,
                        social: None,
                        blocked: false,
                        terminated_at: None,
                        dispute_open: false,
                    },
                );
                if rights.puede_invitar_premium {
                    metrics.premium_pagado += 1;
                } else if rights.premium || social.contains(&account.id) {
                    metrics.premium_promocional += 1;
                }
            }
        }
        Ok(metrics)
    }

    async fn support_account(&self, id: &str) -> Result<Account, ApiError> {
        let a = store::load::<Account>(self.store.as_ref(), id)
            .await?
            .ok_or_else(|| ApiError::new(Code::NoEncontrado))?;
        if a.rol != "usuario" {
            return Err(ApiError::new(Code::Prohibido));
        }
        Ok(a)
    }

    pub async fn admin_recover(&self, s: &SessionCtx, id: &str) -> Result<(), ApiError> {
        self.admin_authorize(s, true).await?;
        let a = self.support_account(id).await?;
        if a.estado != "activa" || a.correo_verificado_en.is_none() {
            return Err(ApiError::new(Code::Prohibido));
        }
        self.hit_subject("soporte_recuperar", &a.id, self.cfg.rates.recuperar_cuenta)
            .await?;
        self.enqueue_recovery(&a, self.now()).await?;
        self.audit(
            "soporte_envia_recuperacion",
            &a.id,
            &[("admin", &s.cuenta_id)],
        )
        .await;
        Ok(())
    }

    pub async fn admin_update(
        &self,
        s: &SessionCtx,
        id: &str,
        update: AdminUpdate,
    ) -> Result<AdminUser, ApiError> {
        self.admin_authorize(s, true).await?;
        let mut a = self.support_account(id).await?;
        if !matches!(a.estado.as_str(), "activa" | "suspendida") {
            return Err(ApiError::new(Code::Prohibido));
        }
        if a.v != update.version {
            return Err(ApiError::new(Code::OperacionDistinta));
        }
        let target = match (update.estado, update.usuario) {
            (Some(AdminState::Activa), None) => "activa",
            (Some(AdminState::Suspendida), None) => "suspendida",
            (None, Some(name)) if valid_username(&name) => {
                return self.admin_rename(s, a, name).await;
            }
            _ => return Err(ApiError::validation()),
        };
        if a.estado == target {
            return Ok(a.into());
        }
        a.estado = target.into();
        let (mut ops, revocations) = self
            .revoke_account_access(id, "estado_soporte", self.now())
            .await?;
        ops.push(store::put(&a));
        self.commit_with_revocations(ops, revocations)
            .await
            .map_err(|e| {
                if e.code == Code::Mantenimiento {
                    e
                } else {
                    ApiError::new(Code::OperacionDistinta)
                }
            })?;
        self.audit(
            "soporte_cambia_estado",
            id,
            &[("admin", &s.cuenta_id), ("estado", target)],
        )
        .await;
        a.v += 1;
        Ok(a.into())
    }
    async fn admin_rename(
        &self,
        s: &SessionCtx,
        mut account: Account,
        name: String,
    ) -> Result<AdminUser, ApiError> {
        if account.usuario == name {
            return Ok(account.into());
        }
        let old = std::mem::replace(&mut account.usuario, name);
        self.store
            .transact(vec![
                store::reserve(&format!("usuario:{}", account.usuario), &account.id),
                store::release(&format!("usuario:{old}")),
                store::put(&account),
            ])
            .await
            .map_err(|e| {
                if e.is_conflict() || e.is_duplicate() {
                    ApiError::new(Code::OperacionDistinta)
                } else {
                    e.into()
                }
            })?;
        self.audit(
            "soporte_cambia_usuario",
            &account.id,
            &[("admin", &s.cuenta_id)],
        )
        .await;
        account.v += 1;
        Ok(account.into())
    }
}
