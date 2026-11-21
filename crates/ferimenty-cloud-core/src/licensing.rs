//! Emision y refresco de licencias (FRL1), revocacion (FRV1) y conjunto de claves (FKS1).

use crate::device::DeviceCtx;
use crate::dto::*;
use crate::entitlements::{EntitlementInput, Entitlements, entitlements};
use crate::error::{ApiError, Code};
use crate::ratelimit::NetId;
use crate::records::*;
use crate::service::Cloud;
use crate::store::{self, Cond, Expect, Op};
use crate::time::{Instant, rfc3339};
use crate::util::*;
use ferimenty_licensing::license::{
    ADAPTIVE_LEASE_SECS, Lease, LeaseSource, License, MAX_LEASE_SECS, seal_license,
};
use ferimenty_licensing::revocation::{RevocationList, seal_revocation};
use ferimenty_licensing::time::SECS_PER_DAY;
use ferimenty_licensing::{Effort, FORMAT_VERSION, ISSUER, Plan, SubjectKind};

pub struct AccountRights {
    pub ent: Entitlements,
    pub version: u64,
    pub riesgo: bool,
}

/// Elemento de la lista de revocacion: (tipo, valor, motivo).
pub type RevItem = (String, String, String);

impl Cloud {
    pub(crate) async fn account_rights(
        &self,
        cuenta_id: &str,
        now: Instant,
    ) -> Result<AccountRights, ApiError> {
        let acc = store::load::<Account>(self.store.as_ref(), cuenta_id).await?;
        let sub = store::load::<Subscription>(self.store.as_ref(), cuenta_id).await?;
        let blocked = acc
            .as_ref()
            .is_none_or(|a| matches!(a.estado.as_str(), "suspendida" | "cerrada"));
        let ent = entitlements(
            now,
            &EntitlementInput {
                subscription: sub.as_ref(),
                blocked,
                terminated_at: None,
                dispute_open: false,
            },
        );
        let version = store::load::<EntitlementsRec>(self.store.as_ref(), cuenta_id)
            .await?
            .map(|r| r.version)
            .unwrap_or(0);
        Ok(AccountRights {
            ent,
            version,
            riesgo: acc.is_some_and(|a| a.riesgo),
        })
    }

    pub async fn rev_epoch(&self) -> Result<u64, ApiError> {
        Ok(store::load::<Meta>(self.store.as_ref(), "rev_epoch")
            .await?
            .map(|m| m.n)
            .unwrap_or(0))
    }

    pub(crate) async fn active_link(&self, install_id: &str) -> Result<Option<AppLink>, ApiError> {
        let Some(id) =
            store::lookup(self.store.as_ref(), &format!("vinc_inst:{install_id}")).await?
        else {
            return Ok(None);
        };
        Ok(store::load::<AppLink>(self.store.as_ref(), &id)
            .await?
            .filter(|l| l.estado == "activo"))
    }

    /// Construye (sin persistir) la licencia: premium solo con vinculo activo y suscripcion vigente.
    pub(crate) async fn build_license(
        &self,
        inst: &Installation,
        premium_link: Option<&AppLink>,
        now: Instant,
    ) -> Result<(LicenseRecord, LicenciaDto), ApiError> {
        let (sub_tipo, sub) = match &inst.cuenta_id {
            Some(c) => (SubjectKind::Cuenta, c.clone()),
            None => (SubjectKind::Instalacion, inst.install_id.clone()),
        };
        let rev_epoch = self.rev_epoch().await?;
        let jti = format!("lic-{}", random_hex(self.rng.as_ref(), 12));
        let mut lic = License {
            ver: FORMAT_VERSION,
            iss: ISSUER.into(),
            sub: sub.clone(),
            sub_tipo,
            jti: jti.clone(),
            kid: self.keys.kid.clone(),
            cnf: inst.did.clone(),
            plan: Plan::Gratis,
            esfuerzo_max: Effort::Medium,
            premium_hasta: None,
            tope_dia: Some(ferimenty_licensing::license::FREE_DAILY_CAP),
            regen_por_video: Some(ferimenty_licensing::license::FREE_REGEN_PER_VIDEO),
            zona: self.cfg.zona_default.clone(),
            iat: now,
            exp: now + self.cfg.free_lease_secs,
            bundle_min: self.cfg.bundle_min,
            rev_epoch,
            min_version: self.cfg.min_version.clone(),
            lease: None,
        };
        let mut derechos_version = 0;
        if let (Some(_), Some(cuenta)) = (premium_link, &inst.cuenta_id) {
            let r = self.account_rights(cuenta, now).await?;
            if r.ent.premium
                && let Some(hasta) = r.ent.premium_hasta_nominal
                && hasta > now
            {
                derechos_version = r.version;
                let mut exp =
                    (hasta + i64::from(r.ent.gracia_dias) * SECS_PER_DAY).min(now + MAX_LEASE_SECS);
                if r.riesgo {
                    exp = exp.min(now + ADAPTIVE_LEASE_SECS); // PD-5
                }
                lic.plan = Plan::Premium;
                lic.esfuerzo_max = Effort::High;
                lic.premium_hasta = Some(hasta);
                lic.tope_dia = None;
                lic.regen_por_video = None;
                lic.exp = exp;
                lic.lease = Some(Lease {
                    fuente: LeaseSource::Suscripcion,
                    fuente_hasta: hasta,
                    gracia_dias: r.ent.gracia_dias,
                    generacion_offline: true,
                    adaptable: r.riesgo,
                    bundle_max: self.cfg.bundle_max,
                    // Marcador (P-9): el sellado real de la llave de contenido es de C4b.
                    llave_sellada_sha256: sha256_hex(
                        format!("ferimenty/lease-key/v1|{}|{jti}", inst.did).as_bytes(),
                    ),
                    cnf_cifrado: inst.clave_cifrado_hash.clone(),
                });
            }
        }
        let frl1 = seal_license(&lic, self.keys.signing()).map_err(|_| ApiError::unavailable())?;
        let premium = lic.plan == Plan::Premium;
        let rec = LicenseRecord {
            jti,
            sujeto_tipo: if sub_tipo == SubjectKind::Cuenta {
                "cuenta"
            } else {
                "instalacion"
            }
            .into(),
            sujeto_id: sub,
            dispositivo_id: inst.did.clone(),
            plan: if premium { "premium" } else { "gratis" }.into(),
            tipo: if premium { "lease" } else { "corto" }.into(),
            iat: now,
            exp: lic.exp,
            frl1,
            estado: "vigente".into(),
            derechos_version,
            rev_epoch,
            purgar_en: lic.exp + 60 * SECS_PER_DAY,
            v: 0,
        };
        let dto = self.license_dto(&rec, now);
        Ok((rec, dto))
    }

    pub(crate) fn license_dto(&self, rec: &LicenseRecord, now: Instant) -> LicenciaDto {
        let premium = rec.plan == "premium";
        LicenciaDto {
            frl1: rec.frl1.clone(),
            tipo: rec.tipo.clone(),
            exp: rfc3339(rec.exp),
            alcance: if premium {
                vec![
                    "p1_online".into(),
                    "generar_offline".into(),
                    "premium_ui".into(),
                ]
            } else {
                vec!["p1_online".into()]
            },
            rev_epoch: rec.rev_epoch,
            llave_lease_sellada: None,
            hora_servidor: rfc3339(now),
        }
    }

    /// Licencia vigente del dispositivo (misma si aun no vence y sigue siendo del plan correcto) o una nueva.
    pub(crate) async fn current_or_new_license(
        &self,
        inst: &Installation,
        now: Instant,
    ) -> Result<(LicenseRecord, LicenciaDto), ApiError> {
        let key = format!("liccur:{}", inst.did);
        if let Some(j) = store::lookup(self.store.as_ref(), &key).await?
            && let Some(r) = store::load::<LicenseRecord>(self.store.as_ref(), &j).await?
            && r.estado == "vigente"
            && r.exp > now + 60
            && r.plan == "gratis"
        {
            let dto = self.license_dto(&r, now);
            return Ok((r, dto));
        }
        let link = self.active_link(&inst.install_id).await?;
        let (rec, dto) = self.build_license(inst, link.as_ref(), now).await?;
        self.store
            .transact(vec![store::ins(&rec), store::retarget(&key, &rec.jti)])
            .await?;
        Ok((rec, dto))
    }

    /// `POST /v1/licencia/renovar`.
    pub async fn licencia_renovar(
        &self,
        net: &NetId,
        ctx: &DeviceCtx,
        bearer: Option<&str>,
        req: LicenciaSolicitud,
    ) -> Result<LicenciaDto, ApiError> {
        let now = self.clock.now();
        self.hit_net("lic_renovar", net, self.cfg.rates.licencia_renovar_red)
            .await?;
        self.hit_subject(
            "lic_renovar_d",
            &ctx.did,
            self.cfg.rates.licencia_renovar_dispositivo,
        )
        .await?;
        if req.install_id != ctx.installation.install_id {
            return Err(ApiError::new(Code::PosesionInvalida));
        }
        self.check_build(&req.integridad.build_id)?;
        if self.is_revoked("did", &ctx.did).await? {
            return Err(ApiError::new(Code::LicenciaRevocada));
        }
        let link = match bearer {
            Some(b) => Some(self.authenticate_app_token(ctx, b).await?),
            None => None,
        };
        let (rec, dto) = self
            .build_license(&ctx.installation, link.as_ref(), now)
            .await?;
        let key = format!("liccur:{}", ctx.did);
        let op = if store::lookup(self.store.as_ref(), &key).await?.is_some() {
            store::retarget(&key, &rec.jti)
        } else {
            store::reserve(&key, &rec.jti)
        };
        self.store.transact(vec![store::ins(&rec), op]).await?;
        Ok(dto)
    }

    pub(crate) async fn is_revoked(&self, tipo: &str, valor: &str) -> Result<bool, ApiError> {
        Ok(self
            .store
            .get("revocaciones", &format!("{tipo}:{valor}"))
            .await?
            .is_some())
    }

    /// Operaciones que revocan un vinculo y los `jti` premium vigentes de su dispositivo.
    pub(crate) async fn revoke_link_ops(
        &self,
        link: &AppLink,
        motivo: &str,
        now: Instant,
    ) -> Result<(Vec<Op>, Vec<RevItem>), ApiError> {
        let mut l = link.clone();
        l.estado = "revocado".into();
        l.revocado_en = Some(now);
        l.motivo_revocacion = Some(motivo.into());
        l.purgar_en = Some(now + 30 * SECS_PER_DAY);
        let mut ops = vec![
            store::put(&l),
            store::del_key("uniq", &format!("vinc_inst:{}", link.install_id)),
        ];
        let mut items = Vec::new();
        let lics = store::find::<LicenseRecord>(
            self.store.as_ref(),
            &[
                Cond::eq("dispositivo_id", link.dispositivo_id.as_str()),
                Cond::eq("plan", "premium"),
                Cond::eq("estado", "vigente"),
            ],
            None,
            200,
        )
        .await?;
        for mut r in lics.into_iter().filter(|r| r.exp > now) {
            items.push(("jti".to_string(), r.jti.clone(), motivo.to_string()));
            r.estado = "revocada".into();
            ops.push(store::put(&r));
        }
        Ok((ops, items))
    }

    pub(crate) async fn revoke_device_access(
        &self,
        _did: &str,
        install_id: &str,
        motivo: &str,
        now: Instant,
    ) -> Result<(Vec<Op>, Vec<RevItem>), ApiError> {
        match self.active_link(install_id).await? {
            Some(l) => self.revoke_link_ops(&l, motivo, now).await,
            None => Ok((vec![], vec![])),
        }
    }

    /// Sesiones web + vinculos activos de la cuenta (cambio de contrasena, cierre, `tipo=cuenta`).
    pub(crate) async fn revoke_account_access(
        &self,
        cuenta_id: &str,
        motivo: &str,
        now: Instant,
    ) -> Result<(Vec<Op>, Vec<RevItem>), ApiError> {
        let mut ops = Vec::new();
        let mut items = Vec::new();
        for mut s in store::find::<WebSession>(
            self.store.as_ref(),
            &[Cond::eq("cuenta_id", cuenta_id)],
            None,
            500,
        )
        .await?
        {
            if !s.revocada {
                s.revocada = true;
                ops.push(store::put(&s));
            }
        }
        for l in store::find::<AppLink>(
            self.store.as_ref(),
            &[
                Cond::eq("cuenta_id", cuenta_id),
                Cond::eq("estado", "activo"),
            ],
            None,
            50,
        )
        .await?
        {
            let (o, i) = self.revoke_link_ops(&l, motivo, now).await?;
            ops.extend(o);
            items.extend(i);
        }
        Ok((ops, items))
    }

    /// Aplica `ops` y las entradas de revocacion con un `rev_epoch` nuevo, de forma atomica.
    pub(crate) async fn commit_with_revocations(
        &self,
        ops: Vec<Op>,
        items: Vec<RevItem>,
    ) -> Result<u64, ApiError> {
        if items.is_empty() {
            self.store.transact(ops).await?;
            return self.rev_epoch().await;
        }
        let now = self.clock.now();
        for _ in 0..8 {
            let meta = store::load::<Meta>(self.store.as_ref(), "rev_epoch").await?;
            let n = meta.as_ref().map(|m| m.n).unwrap_or(0) + 1;
            let m = Meta {
                name: "rev_epoch".into(),
                n,
                v: meta.as_ref().map(|m| m.v).unwrap_or(0),
            };
            let mut all = ops.clone();
            all.push(if meta.is_some() {
                store::put(&m)
            } else {
                Op::Put {
                    coll: "meta",
                    id: "rev_epoch".into(),
                    doc: store::to_doc(&m),
                    expect: Expect::Absent,
                }
            });
            for (tipo, valor, motivo) in &items {
                let r = Revocation {
                    key: format!("{tipo}:{valor}"),
                    tipo: tipo.clone(),
                    valor: valor.clone(),
                    rev_epoch: n,
                    motivo: motivo.clone(),
                    en: now,
                    purgar_en: now + 36 * SECS_PER_DAY,
                    v: 0,
                };
                all.push(store::upsert(&r));
            }
            match self.store.transact(all).await {
                Ok(()) => return Ok(n),
                Err(e) if e.is_conflict() || e.is_duplicate() => continue,
                Err(e) => return Err(e.into()),
            }
        }
        Err(ApiError::unavailable())
    }

    /// `POST /v1/licencia/revocar` (sobre lo propio, sesion web).
    pub async fn licencia_revocar(
        &self,
        cuenta_id: &str,
        req: RevocarSolicitud,
    ) -> Result<RevocarRespuesta, ApiError> {
        let now = self.clock.now();
        self.hit_subject("revocar", cuenta_id, self.cfg.rates.web_cuenta_escritura)
            .await?;
        if ![
            "cierre_sesion",
            "cambio_credenciales",
            "dispositivos_web",
            "reembolso",
            "disputa",
            "baja_pirateria",
            "menor",
            "manual",
        ]
        .contains(&req.motivo.as_str())
        {
            return Err(ApiError::validation());
        }
        let owns_install = |i: &Installation| i.cuenta_id.as_deref() == Some(cuenta_id);
        let (ops, items) = match req.tipo.as_str() {
            "vinculo" => {
                let l = store::load::<AppLink>(self.store.as_ref(), &req.valor)
                    .await?
                    .ok_or(ApiError::new(Code::NoEncontrado))?;
                if l.cuenta_id != cuenta_id {
                    return Err(ApiError::new(Code::Prohibido));
                }
                self.revoke_link_ops(&l, &req.motivo, now).await?
            }
            "did" | "jti" => {
                let did = if req.tipo == "jti" {
                    store::load::<LicenseRecord>(self.store.as_ref(), &req.valor)
                        .await?
                        .ok_or(ApiError::new(Code::NoEncontrado))?
                        .dispositivo_id
                } else {
                    req.valor.clone()
                };
                let iid = store::lookup(self.store.as_ref(), &format!("did:{did}"))
                    .await?
                    .ok_or(ApiError::new(Code::NoEncontrado))?;
                let inst = store::load::<Installation>(self.store.as_ref(), &iid)
                    .await?
                    .ok_or(ApiError::new(Code::NoEncontrado))?;
                if !owns_install(&inst) {
                    return Err(ApiError::new(Code::Prohibido));
                }
                self.revoke_device_access(&did, &iid, &req.motivo, now)
                    .await?
            }
            "cuenta" => {
                if req.valor != cuenta_id {
                    return Err(ApiError::new(Code::Prohibido));
                }
                self.revoke_account_access(cuenta_id, &req.motivo, now)
                    .await?
            }
            _ => return Err(ApiError::validation()),
        };
        let n = items.len() as u32;
        let epoch = self.commit_with_revocations(ops, items).await?;
        self.audit(
            "licencia_revocada",
            &cuenta_id[..8.min(cuenta_id.len())],
            &[("tipo", &req.tipo), ("motivo", &req.motivo)],
        )
        .await;
        Ok(RevocarRespuesta {
            rev_epoch: epoch,
            revocadas: n,
        })
    }

    /// `GET /v1/revocaciones/lista`: `None` = 304 (el cliente ya conoce ese epoch).
    pub async fn lista_revocacion(
        &self,
        net: &NetId,
        desde: Option<u64>,
    ) -> Result<Option<ListaRevocacion>, ApiError> {
        let now = self.clock.now();
        self.hit_net("consulta", net, self.cfg.rates.consulta_red)
            .await?;
        let epoch = self.rev_epoch().await?;
        if desde.is_some_and(|d| d >= epoch && epoch > 0) {
            return Ok(None);
        }
        let mut l = RevocationList::new(&self.keys.kid, epoch, now);
        for r in store::find::<Revocation>(
            self.store.as_ref(),
            &[Cond::gt("purgar_en", now)],
            None,
            100_000,
        )
        .await?
        {
            match r.tipo.as_str() {
                "jti" => l.jtis.push(r.valor),
                "did" => l.dids.push(r.valor),
                "kid" => l.kids.push(r.valor),
                _ => {}
            }
        }
        l.min_version = self.cfg.min_version.clone();
        l.normalize();
        let frv1 = seal_revocation(&l, self.keys.signing()).map_err(|_| ApiError::unavailable())?;
        Ok(Some(ListaRevocacion {
            rev_epoch: epoch,
            publicado_en: rfc3339(now),
            kid: self.keys.kid.clone(),
            frv1,
        }))
    }

    pub async fn conjunto_claves(&self, net: &NetId) -> Result<ConjuntoClaves, ApiError> {
        self.hit_net("consulta", net, self.cfg.rates.consulta_red)
            .await?;
        Ok(ConjuntoClaves {
            serial: self.keys.keyset_serial,
            fks1: self.keys.fks1.clone(),
            hora_servidor: rfc3339(self.clock.now()),
        })
    }
}
