//! Enlace de la app con la cuenta web (18 §7.6, H-07): PKCE + loopback y codigo de dispositivo (RFC 8628).

use crate::auth::SessionCtx;
use crate::device::DeviceCtx;
use crate::dto::*;
use crate::error::{ApiError, Code};
use crate::ratelimit::NetId;
use crate::records::*;
use crate::service::Cloud;
use crate::store::{self, Cond, Op};
use crate::time::{Instant, day_of, rfc3339};
use crate::util::*;
use ferimenty_licensing::quota::{LedgerEvent, Reserve};
use ferimenty_licensing::time::day_index;
use ferimenty_licensing::types::ReserveSource;
use sha2::{Digest, Sha256};

const USER_CODE_ALPHABET: &[u8] = b"BCDFGHJKLMNPQRSTVWXYZ23456789";

fn gen_user_code(c: &Cloud) -> String {
    let mut s = String::new();
    for i in 0..8 {
        if i == 4 {
            s.push('-');
        }
        s.push(
            USER_CODE_ALPHABET
                [random_below(c.rng.as_ref(), USER_CODE_ALPHABET.len() as u32) as usize]
                as char,
        );
    }
    s
}

pub fn normalize_user_code(s: &str) -> Option<String> {
    let n: String = s
        .chars()
        .filter(|c| *c != '-' && !c.is_whitespace())
        .map(|c| c.to_ascii_uppercase())
        .collect();
    (n.len() == 8 && n.bytes().all(|b| USER_CODE_ALPHABET.contains(&b))).then_some(n)
}

fn is_unreserved(value: &str) -> bool {
    value
        .bytes()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.' | b'~'))
}

fn pkce_ok(verifier: &str, challenge: &str) -> bool {
    ct_eq(
        b64url(&Sha256::digest(verifier.as_bytes())).as_bytes(),
        challenge.as_bytes(),
    )
}

/// Resultado de aprobar o rechazar un enlace por loopback: URL de redireccion (303).
pub struct Redirect(pub String);

impl Cloud {
    fn equipo_label(install_id: &str) -> String {
        format!(
            "Ferimenty (instalacion ...{})",
            &install_id[install_id.len() - 4..]
        )
    }

    // ------------------------------------------------------------ PKCE + loopback

    pub async fn app_autorizar(
        &self,
        net: &NetId,
        ctx: &DeviceCtx,
        b: AutorizacionAppSolicitud,
    ) -> Result<AutorizacionAppRespuesta, ApiError> {
        let now = self.clock.now();
        self.hit_net("autorizar", net, self.cfg.rates.autorizar_red)
            .await?;
        self.hit_subject(
            "autorizar_i",
            &b.install_id,
            self.cfg.rates.autorizar_sujeto,
        )
        .await?;
        if b.install_id != ctx.installation.install_id {
            return Err(ApiError::new(Code::PosesionInvalida));
        }
        let ch_ok = b.code_challenge.len() == 43
            && b.code_challenge
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_');
        if b.code_challenge_method != "S256"
            || !ch_ok
            || !is_hex(&b.state_hash, 64)
            || !(49_152..=65_535).contains(&b.puerto_loopback)
        {
            return Err(ApiError::validation());
        }
        let req_id = random_hex(self.rng.as_ref(), 16);
        let a = LinkAuth {
            req_id_hash: sha256_hex(req_id.as_bytes()),
            install_id: b.install_id,
            did: ctx.did.clone(),
            code_challenge: b.code_challenge,
            state_hash: b.state_hash,
            puerto_loopback: b.puerto_loopback,
            estado: "pendiente".into(),
            intentos_canje: 0,
            creado_en: now,
            expira_en: now + self.cfg.link_req_ttl_secs,
            cuenta_id: None,
            code_hash: None,
            code_expira_en: None,
            canjeada_en: None,
            vinculo_id: None,
            purgar_en: now + self.cfg.link_req_ttl_secs + 3_600,
            v: 0,
        };
        self.store.transact(vec![store::ins(&a)]).await?;
        Ok(AutorizacionAppRespuesta {
            req_id,
            expira_en: rfc3339(a.expira_en),
        })
    }

    async fn load_req(&self, req_id: &str, now: Instant) -> Result<LinkAuth, ApiError> {
        let a = store::load::<LinkAuth>(self.store.as_ref(), &sha256_hex(req_id.as_bytes()))
            .await?
            .ok_or(ApiError::new(Code::NoEncontrado))?;
        if now > a.expira_en && a.estado == "pendiente" {
            return Err(ApiError::new(Code::Gone));
        }
        Ok(a)
    }

    pub async fn web_app_consentimiento(
        &self,
        s: &SessionCtx,
        req_id: &str,
    ) -> Result<ConsentimientoVinculo, ApiError> {
        let now = self.clock.now();
        self.hit_subject("web_lectura", &s.cuenta_id, self.cfg.rates.web_cuenta)
            .await?;
        let a = self.load_req(req_id, now).await?;
        if a.estado != "pendiente" {
            return Err(ApiError::new(Code::Gone));
        }
        Ok(ConsentimientoVinculo {
            equipo: Self::equipo_label(&a.install_id),
            solicitado_en: rfc3339(a.creado_en),
            dispositivos_activos: self.active_links(&s.cuenta_id).await?.len() as u32,
            dispositivos_max: self.cfg.max_devices as u32,
        })
    }

    pub async fn web_app_decision(
        &self,
        s: &SessionCtx,
        req_id: &str,
        d: DecisionVinculo,
    ) -> Result<Redirect, ApiError> {
        let now = self.clock.now();
        self.hit_subject(
            "web_decision",
            &s.cuenta_id,
            self.cfg.rates.web_cuenta_escritura,
        )
        .await?;
        if d.decision != "aprobar" && d.decision != "rechazar" {
            return Err(ApiError::validation());
        }
        let mut a = self.load_req(req_id, now).await?;
        if a.estado != "pendiente" {
            return Err(ApiError::new(Code::Gone));
        }
        // `state` viaja de vuelta en la redireccion: solo si su hash coincide con el registrado.
        let state = d.state.as_deref().filter(|st| {
            (1..=256).contains(&st.len())
                && is_unreserved(st)
                && ct_eq(
                    sha256_hex(st.as_bytes()).as_bytes(),
                    a.state_hash.as_bytes(),
                )
        });
        let Some(state) = state else {
            return Err(ApiError::validation());
        };
        let base = format!("http://127.0.0.1:{}/callback", a.puerto_loopback);
        if d.decision == "rechazar" {
            a.estado = "rechazada".into();
            self.store.transact(vec![store::put(&a)]).await?;
            return Ok(Redirect(format!(
                "{base}?error=access_denied&state={state}"
            )));
        }
        if self.active_links(&s.cuenta_id).await?.len() as i64 >= self.cfg.max_devices {
            return Err(ApiError::new(Code::DispositivosMaximos));
        }
        let code = random_token(self.rng.as_ref());
        a.estado = "aprobada".into();
        a.cuenta_id = Some(s.cuenta_id.clone());
        a.code_hash = Some(sha256_hex(code.as_bytes()));
        a.code_expira_en = Some(now + self.cfg.link_code_ttl_secs);
        self.store
            .transact(vec![store::put(&a)])
            .await
            .map_err(|e| {
                if e.is_conflict() {
                    ApiError::new(Code::Gone)
                } else {
                    e.into()
                }
            })?;
        self.audit("enlace_aprobado", &s.cuenta_id[..8], &[]).await;
        Ok(Redirect(format!("{base}?code={code}&state={state}")))
    }

    /// `POST /v1/app/token`: canje del codigo con PKCE y fusion atomica instalacion -> cuenta.
    pub async fn app_token(
        &self,
        net: &NetId,
        ctx: &DeviceCtx,
        b: TokenSolicitud,
    ) -> Result<TokenRespuesta, ApiError> {
        let now = self.clock.now();
        self.hit_net("token", net, self.cfg.rates.token_red).await?;
        let invalid = || ApiError::new(Code::CodigoInvalido);
        if !(43..=128).contains(&b.code_verifier.len())
            || !is_unreserved(&b.code_verifier)
            || !is_hex(&b.install_id, 32)
        {
            return Err(ApiError::validation());
        }
        let code_hash = sha256_hex(b.code.as_bytes());
        let mut a = store::find_one::<LinkAuth>(
            self.store.as_ref(),
            &[Cond::eq("code_hash", code_hash.as_str())],
        )
        .await?
        .ok_or_else(invalid)?;
        if a.install_id != b.install_id
            || ctx.installation.install_id != b.install_id
            || a.did != ctx.did
        {
            return Err(invalid());
        }
        let keys_ok = parse_claves(&b.claves).is_some_and(|k| {
            k == (
                ctx.installation.clave_ed25519.clone(),
                ctx.installation.clave_x25519.clone(),
            )
        });
        let ok = keys_ok && pkce_ok(&b.code_verifier, &a.code_challenge);
        if a.estado == "canjeada" {
            if !ok {
                return Err(invalid());
            }
            // Replay: se rechaza y se REVOCA el vinculo creado con ese codigo.
            if let Some(vid) = &a.vinculo_id
                && let Some(l) = store::load::<AppLink>(self.store.as_ref(), vid).await?
                && l.estado == "activo"
            {
                let (ops, items) = self.revoke_link_ops(&l, "codigo_replay", now).await?;
                self.commit_with_revocations(ops, items).await?;
                self.audit("codigo_replay", &b.install_id[..8], &[]).await;
            }
            return Err(invalid());
        }
        if a.estado != "aprobada"
            || a.code_expira_en.is_none_or(|e| now > e)
            || a.intentos_canje >= self.cfg.link_code_redeem_attempts
        {
            return Err(invalid());
        }
        if !ok {
            a.intentos_canje += 1;
            let _ = self.store.transact(vec![store::put(&a)]).await;
            return Err(invalid());
        }
        let cuenta = a.cuenta_id.clone().ok_or_else(invalid)?;
        a.estado = "canjeada".into();
        let r = self
            .finish_link(&ctx.installation, &cuenta, vec![store::put(&a)], now)
            .await?;
        Ok(r)
    }

    /// Fusion atomica (H-07) y alta del vinculo. `extra` marca el codigo canjeado en la MISMA transaccion.
    async fn finish_link(
        &self,
        inst0: &Installation,
        cuenta_id: &str,
        extra: Vec<Op>,
        now: Instant,
    ) -> Result<TokenRespuesta, ApiError> {
        let acc = store::load::<Account>(self.store.as_ref(), cuenta_id)
            .await?
            .filter(|a| a.estado == "activa")
            .ok_or(ApiError::new(Code::CodigoInvalido))?;
        for _ in 0..4 {
            let mut inst = store::load::<Installation>(self.store.as_ref(), &inst0.install_id)
                .await?
                .filter(|i| i.estado == "activa")
                .ok_or(ApiError::new(Code::CodigoInvalido))?;
            if inst.cuenta_id.as_deref().is_some_and(|c| c != cuenta_id) {
                return Err(ApiError::new(Code::YaVinculada));
            }
            let existing = self.active_link(&inst.install_id).await?;
            if existing.as_ref().is_some_and(|l| l.cuenta_id != cuenta_id) {
                return Err(ApiError::new(Code::YaVinculada));
            }
            let others = self
                .active_links(cuenta_id)
                .await?
                .into_iter()
                .filter(|l| l.install_id != inst.install_id)
                .count() as i64;
            if others >= self.cfg.max_devices {
                return Err(ApiError::new(Code::DispositivosMaximos));
            }
            let mut ops = extra.clone();
            let mut fusion = ResultadoFusion::default();
            let first = inst.cuenta_id.is_none();
            if first {
                ops.extend(
                    self.fusion_ledger_ops(&inst, cuenta_id, now, &mut fusion)
                        .await?,
                );
                inst.cuenta_id = Some(cuenta_id.to_string());
                inst.migracion = Some(Migration {
                    cuenta_id: cuenta_id.to_string(),
                    en: now,
                });
                ops.push(store::put(&inst));
            }
            fusion.tickets_abiertos_conservados = store::find::<TicketRec>(
                self.store.as_ref(),
                &[Cond::eq("sujeto_id", inst.install_id.as_str())],
                None,
                1000,
            )
            .await?
            .iter()
            .filter(|t| matches!(t.estado.as_str(), "emitido" | "activado"))
            .count() as u32;
            let refresh = random_token(self.rng.as_ref());
            let access = random_token(self.rng.as_ref());
            let link = AppLink {
                vinculo_id: random_hex(self.rng.as_ref(), 16),
                cuenta_id: cuenta_id.to_string(),
                install_id: inst.install_id.clone(),
                dispositivo_id: inst.did.clone(),
                equipo: Self::equipo_label(&inst.install_id),
                refresh_hash: sha256_hex(refresh.as_bytes()),
                refresh_prev: vec![],
                familia_id: random_hex(self.rng.as_ref(), 16),
                estado: "activo".into(),
                creado_en: now,
                rotado_en: now,
                ultimo_uso_dia: day_of(now),
                expira_idle_en: now + self.cfg.refresh_idle_secs,
                expira_abs_en: now + self.cfg.refresh_abs_secs,
                revocado_en: None,
                motivo_revocacion: None,
                access_hash: Some(sha256_hex(access.as_bytes())),
                access_exp: Some(now + self.cfg.access_token_ttl_secs),
                purgar_en: None,
                v: 0,
            };
            let key = format!("vinc_inst:{}", inst.install_id);
            if let Some(old) = &existing {
                let mut o = old.clone();
                o.estado = "revocado".into();
                o.revocado_en = Some(now);
                o.motivo_revocacion = Some("cierre_sesion".into());
                o.purgar_en = Some(now + 30 * 86_400);
                ops.push(store::put(&o));
                ops.push(store::retarget(&key, &link.vinculo_id));
            } else if store::lookup(self.store.as_ref(), &key).await?.is_some() {
                ops.push(store::retarget(&key, &link.vinculo_id));
            } else {
                ops.push(store::reserve(&key, &link.vinculo_id));
            }
            ops.push(store::ins(&link));
            match self.store.transact(ops).await {
                Ok(()) => {
                    let (rec, licencia) = self.build_license(&inst, Some(&link), now).await?;
                    let lk = format!("liccur:{}", inst.did);
                    let op = if store::lookup(self.store.as_ref(), &lk).await?.is_some() {
                        store::retarget(&lk, &rec.jti)
                    } else {
                        store::reserve(&lk, &rec.jti)
                    };
                    self.store.transact(vec![store::ins(&rec), op]).await?;
                    self.audit("vinculo_creado", &cuenta_id[..8], &[]).await;
                    self.mail_linked(&acc);
                    return Ok(TokenRespuesta {
                        token_actualizacion: refresh,
                        token_acceso: access,
                        token_acceso_expira_en: rfc3339(link.access_exp.unwrap_or(now)),
                        vinculo_id: link.vinculo_id,
                        cuenta: Some(CuentaRef {
                            id: acc.id.clone(),
                            usuario: acc.usuario.clone(),
                        }),
                        licencia,
                        fusion,
                        hora_servidor: rfc3339(now),
                    });
                }
                Err(e) if e.is_conflict() || e.is_duplicate() => continue,
                Err(e) => return Err(e.into()),
            }
        }
        Err(ApiError::new(Code::CodigoInvalido))
    }

    fn mail_linked(&self, acc: &Account) {
        use crate::ports::{Mail, MailKind};
        let _ = self.mailer.enqueue(Mail {
            to: acc.correo.clone(),
            kind: MailKind::DeviceLinked,
            lang: "es",
            vars: Default::default(),
            idem: format!("linked:{}:{}", acc.id, self.clock.now()),
        });
    }

    /// Suma (no duplica) los usos del dia UTC de la instalacion al ledger de la cuenta.
    async fn fusion_ledger_ops(
        &self,
        inst: &Installation,
        cuenta_id: &str,
        now: Instant,
        f: &mut ResultadoFusion,
    ) -> Result<Vec<Op>, ApiError> {
        let today = day_index(now);
        let src = self.load_ledger("instalacion", &inst.install_id).await?;
        let next_idx = self.next_ledger_index("cuenta", cuenta_id).await?;
        let refunded: std::collections::HashSet<&str> = src
            .iter()
            .filter_map(|event| {
                if let LedgerEvent::Refund { tid, .. } = event {
                    Some(tid.as_str())
                } else {
                    None
                }
            })
            .collect();
        let mut ops = Vec::new();
        for ev in &src {
            if let LedgerEvent::Ticket {
                request_id,
                tid,
                at,
                kind,
                parent_tid,
                effort,
                mode,
                reserve,
            } = ev
                && reserve.day == today
                && !refunded.contains(tid.as_str())
                && matches!(reserve.source, ReserveSource::Dia | ReserveSource::Regen)
            {
                let migrated = LedgerEvent::Ticket {
                    request_id: format!("mig:{request_id}"),
                    tid: format!("mig:{tid}"),
                    at: *at,
                    kind: *kind,
                    parent_tid: parent_tid.as_ref().map(|p| format!("mig:{p}")),
                    effort: *effort,
                    mode: *mode,
                    reserve: Reserve {
                        source: reserve.source,
                        day: reserve.day,
                        units: reserve.units,
                        grant_id: None,
                    },
                };
                ops.push(self.ledger_insert_op(
                    "cuenta",
                    cuenta_id,
                    next_idx + ops.len() as u64,
                    &migrated,
                    now,
                )?);
                f.usos_del_dia_sumados += 1;
            }
        }
        Ok(ops)
    }

    // ------------------------------------------------------------ renovar, cerrar sesion

    /// Token de acceso (10 min) del vinculo: bearer opaco + dispositivo.
    pub(crate) async fn authenticate_app_token(
        &self,
        ctx: &DeviceCtx,
        bearer: &str,
    ) -> Result<AppLink, ApiError> {
        let now = self.clock.now();
        let un = || ApiError::new(Code::NoAutenticado);
        let h = sha256_hex(bearer.as_bytes());
        let l =
            store::find_one::<AppLink>(self.store.as_ref(), &[Cond::eq("access_hash", h.as_str())])
                .await?
                .ok_or_else(un)?;
        if l.dispositivo_id != ctx.did {
            return Err(un());
        }
        if l.estado != "activo" {
            return Err(ApiError::new(Code::LicenciaRevocada));
        }
        if l.access_exp.is_none_or(|e| now >= e)
            || now >= l.expira_abs_en
            || now >= l.expira_idle_en
        {
            return Err(un());
        }
        Ok(l)
    }

    pub async fn app_token_renovar(
        &self,
        net: &NetId,
        ctx: &DeviceCtx,
        b: RenovarToken,
    ) -> Result<TokenRespuesta, ApiError> {
        let now = self.clock.now();
        self.hit_net("renovar", net, self.cfg.rates.renovar_red)
            .await?;
        let h = sha256_hex(b.token_actualizacion.as_bytes());
        if let Some(l) =
            store::find_one::<AppLink>(self.store.as_ref(), &[Cond::eq("refresh_prev", h.as_str())])
                .await?
        {
            if l.dispositivo_id != ctx.did {
                return Err(ApiError::new(Code::Prohibido));
            }
            // Token ya rotado: se revoca toda la familia.
            if l.estado == "activo" {
                let (ops, items) = self.revoke_link_ops(&l, "reuso_token", now).await?;
                self.commit_with_revocations(ops, items).await?;
                self.audit("reuso_detectado", &l.vinculo_id[..8], &[]).await;
            }
            return Err(ApiError::new(Code::ReusoDetectado));
        }
        let mut l = store::find_one::<AppLink>(
            self.store.as_ref(),
            &[Cond::eq("refresh_hash", h.as_str())],
        )
        .await?
        .ok_or(ApiError::new(Code::NoAutenticado))?;
        if l.dispositivo_id != ctx.did {
            return Err(ApiError::new(Code::Prohibido));
        }
        self.hit_subject("renovar_v", &l.vinculo_id, self.cfg.rates.renovar_vinculo)
            .await?;
        if l.estado != "activo" {
            return Err(ApiError::new(Code::LicenciaRevocada));
        }
        if now >= l.expira_idle_en || now >= l.expira_abs_en {
            return Err(ApiError::new(Code::NoAutenticado));
        }
        let acc = store::load::<Account>(self.store.as_ref(), &l.cuenta_id)
            .await?
            .filter(|a| a.estado == "activa")
            .ok_or(ApiError::new(Code::LicenciaRevocada))?;
        let refresh = random_token(self.rng.as_ref());
        let access = random_token(self.rng.as_ref());
        l.refresh_prev.push(l.refresh_hash.clone());
        if l.refresh_prev.len() > 20 {
            l.refresh_prev.remove(0);
        }
        l.refresh_hash = sha256_hex(refresh.as_bytes());
        l.rotado_en = now;
        l.ultimo_uso_dia = day_of(now);
        l.expira_idle_en = (now + self.cfg.refresh_idle_secs).min(l.expira_abs_en);
        l.access_hash = Some(sha256_hex(access.as_bytes()));
        l.access_exp = Some(now + self.cfg.access_token_ttl_secs);
        let (rec, licencia) = self.build_license(&ctx.installation, Some(&l), now).await?;
        let current = format!("liccur:{}", ctx.did);
        self.store
            .transact(vec![
                store::put(&l),
                store::ins(&rec),
                store::retarget(&current, &rec.jti),
            ])
            .await
            .map_err(|e| {
                if e.is_conflict() {
                    ApiError::new(Code::NoAutenticado)
                } else {
                    e.into()
                }
            })?;
        Ok(TokenRespuesta {
            token_actualizacion: refresh,
            token_acceso: access,
            token_acceso_expira_en: rfc3339(l.access_exp.unwrap_or(now)),
            vinculo_id: l.vinculo_id,
            cuenta: Some(CuentaRef {
                id: acc.id,
                usuario: acc.usuario,
            }),
            licencia,
            fusion: ResultadoFusion::default(),
            hora_servidor: rfc3339(now),
        })
    }

    pub async fn app_cerrar_sesion(
        &self,
        net: &NetId,
        ctx: &DeviceCtx,
        bearer: &str,
    ) -> Result<(), ApiError> {
        let now = self.clock.now();
        self.hit_net("cerrar_sesion", net, self.cfg.rates.cerrar_sesion)
            .await?;
        let l = self.authenticate_app_token(ctx, bearer).await?;
        let (ops, items) = self.revoke_link_ops(&l, "cierre_sesion", now).await?;
        self.commit_with_revocations(ops, items).await?;
        self.audit(
            "vinculo_revocado",
            &l.vinculo_id[..8],
            &[("motivo", "cierre_sesion")],
        )
        .await;
        Ok(())
    }

    // ------------------------------------------------------------ codigo de dispositivo (RFC 8628)

    pub async fn dispositivo_autorizar(
        &self,
        net: &NetId,
        ctx: &DeviceCtx,
    ) -> Result<DispositivoAutorizarRespuesta, ApiError> {
        let now = self.clock.now();
        self.hit_net("disp_auth", net, self.cfg.rates.dispositivo_auth_red)
            .await?;
        if self
            .active_link(&ctx.installation.install_id)
            .await?
            .is_some()
        {
            return Err(ApiError::new(Code::YaVinculada));
        }
        let device_code = random_token(self.rng.as_ref());
        let user_code = gen_user_code(self);
        let d = DeviceCode {
            device_code_hash: sha256_hex(device_code.as_bytes()),
            user_code_hash: sha256_hex(
                normalize_user_code(&user_code)
                    .unwrap_or_default()
                    .as_bytes(),
            ),
            install_id: ctx.installation.install_id.clone(),
            did: ctx.did.clone(),
            estado: "pendiente".into(),
            intentos: 0,
            intervalo_s: self.cfg.device_interval_s,
            creado_en: now,
            expira_en: now + self.cfg.device_code_ttl_secs,
            cuenta_id: None,
            ultima_consulta_en: None,
            purgar_en: now + self.cfg.device_code_ttl_secs + 3_600,
            v: 0,
        };
        self.store.transact(vec![store::ins(&d)]).await?;
        Ok(DispositivoAutorizarRespuesta {
            device_code,
            user_code,
            expires_in: self.cfg.device_code_ttl_secs,
            interval: self.cfg.device_interval_s,
        })
    }

    pub async fn web_vincular_codigo(
        &self,
        net: &NetId,
        s: &SessionCtx,
        b: CodigoUsuario,
    ) -> Result<ConsentimientoVinculo, ApiError> {
        let now = self.clock.now();
        self.hit_net("vincular", net, self.cfg.rates.vincular_codigo_red)
            .await?;
        self.hit_subject(
            "vincular_c",
            &s.cuenta_id,
            self.cfg.rates.vincular_codigo_cuenta,
        )
        .await?;
        let norm = normalize_user_code(&b.user_code).ok_or_else(ApiError::validation)?;
        let h = sha256_hex(norm.as_bytes());
        let mut d = store::find_one::<DeviceCode>(
            self.store.as_ref(),
            &[
                Cond::eq("user_code_hash", h.as_str()),
                Cond::eq("estado", "pendiente"),
            ],
        )
        .await?
        .filter(|d| now <= d.expira_en)
        .ok_or_else(|| ApiError::new(Code::NoEncontrado))?;
        d.intentos += 1;
        if d.intentos > self.cfg.device_user_code_attempts {
            d.estado = "invalidada".into();
            let _ = self.store.transact(vec![store::put(&d)]).await;
            return Err(ApiError::new(Code::NoEncontrado));
        }
        // La decision se aplica al ultimo codigo mostrado a esta cuenta.
        d.cuenta_id = Some(s.cuenta_id.clone());
        let activos = self.active_links(&s.cuenta_id).await?.len() as u32;
        let (inst, ts) = (d.install_id.clone(), d.creado_en);
        self.store.transact(vec![store::put(&d)]).await?;
        Ok(ConsentimientoVinculo {
            equipo: Self::equipo_label(&inst),
            solicitado_en: rfc3339(ts),
            dispositivos_activos: activos,
            dispositivos_max: self.cfg.max_devices as u32,
        })
    }

    pub async fn web_vincular_decision(
        &self,
        s: &SessionCtx,
        b: DecisionVinculo,
    ) -> Result<(), ApiError> {
        let now = self.clock.now();
        self.hit_subject(
            "vincular_d",
            &s.cuenta_id,
            self.cfg.rates.web_cuenta_escritura,
        )
        .await?;
        if b.decision != "aprobar" && b.decision != "rechazar" {
            return Err(ApiError::validation());
        }
        let mut d = store::find::<DeviceCode>(
            self.store.as_ref(),
            &[
                Cond::eq("cuenta_id", s.cuenta_id.as_str()),
                Cond::eq("estado", "pendiente"),
            ],
            Some(store::Sort {
                field: "creado_en",
                desc: true,
            }),
            1,
        )
        .await?
        .pop()
        .ok_or(ApiError::new(Code::NoEncontrado))?;
        if now > d.expira_en {
            return Err(ApiError::new(Code::Gone));
        }
        if b.decision == "rechazar" {
            d.estado = "rechazada".into();
        } else {
            if self.active_links(&s.cuenta_id).await?.len() as i64 >= self.cfg.max_devices {
                return Err(ApiError::new(Code::DispositivosMaximos));
            }
            d.estado = "aprobada".into();
        }
        self.store
            .transact(vec![store::put(&d)])
            .await
            .map_err(|e| {
                if e.is_conflict() {
                    ApiError::new(Code::TicketEstadoInvalido)
                } else {
                    e.into()
                }
            })?;
        Ok(())
    }

    pub async fn dispositivo_token(
        &self,
        net: &NetId,
        ctx: &DeviceCtx,
        b: DispositivoTokenSolicitud,
    ) -> Result<TokenRespuesta, ApiError> {
        let now = self.clock.now();
        self.hit_net("disp_token", net, self.cfg.rates.dispositivo_auth_red)
            .await?;
        let mut d =
            store::load::<DeviceCode>(self.store.as_ref(), &sha256_hex(b.device_code.as_bytes()))
                .await?
                .ok_or(ApiError::new(Code::CodigoInvalido))?;
        let keys_ok = parse_claves(&b.claves).is_some_and(|k| {
            k == (
                ctx.installation.clave_ed25519.clone(),
                ctx.installation.clave_x25519.clone(),
            )
        });
        if d.install_id != b.install_id || d.did != ctx.did || !keys_ok {
            return Err(ApiError::new(Code::CodigoInvalido));
        }
        if let Some(last) = d.ultima_consulta_en
            && now - last < d.intervalo_s
        {
            d.intervalo_s += 5;
            d.ultima_consulta_en = Some(now);
            let _ = self.store.transact(vec![store::put(&d)]).await;
            return Err(ApiError::new(Code::SlowDown));
        }
        if now > d.expira_en && matches!(d.estado.as_str(), "pendiente" | "aprobada") {
            return Err(ApiError::new(Code::ExpiredToken));
        }
        match d.estado.as_str() {
            "pendiente" => {
                d.ultima_consulta_en = Some(now);
                let _ = self.store.transact(vec![store::put(&d)]).await;
                Err(ApiError::new(Code::AuthorizationPending))
            }
            "rechazada" => Err(ApiError::new(Code::AccessDenied)),
            "expirada" | "invalidada" => Err(ApiError::new(Code::ExpiredToken)),
            "aprobada" => {
                let cuenta = d
                    .cuenta_id
                    .clone()
                    .ok_or(ApiError::new(Code::CodigoInvalido))?;
                d.estado = "canjeada".into();
                d.ultima_consulta_en = Some(now);
                self.finish_link(&ctx.installation, &cuenta, vec![store::put(&d)], now)
                    .await
            }
            _ => Err(ApiError::new(Code::CodigoInvalido)),
        }
    }

    // ------------------------------------------------------------ dispositivos del usuario

    pub async fn web_dispositivos(&self, s: &SessionCtx) -> Result<Vec<Dispositivo>, ApiError> {
        self.hit_subject("web_lectura", &s.cuenta_id, self.cfg.rates.web_cuenta)
            .await?;
        Ok(self
            .active_links(&s.cuenta_id)
            .await?
            .into_iter()
            .map(|l| Dispositivo {
                vinculo_id: l.vinculo_id,
                equipo: l.equipo,
                creado_en: rfc3339(l.creado_en),
                ultimo_uso_dia: Some(l.ultimo_uso_dia),
            })
            .collect())
    }

    pub async fn web_dispositivo_revocar(
        &self,
        s: &SessionCtx,
        vinculo_id: &str,
    ) -> Result<(), ApiError> {
        let now = self.clock.now();
        self.hit_subject(
            "web_decision",
            &s.cuenta_id,
            self.cfg.rates.web_cuenta_escritura,
        )
        .await?;
        let l = store::load::<AppLink>(self.store.as_ref(), vinculo_id)
            .await?
            .filter(|l| l.cuenta_id == s.cuenta_id && l.estado == "activo")
            .ok_or(ApiError::new(Code::NoEncontrado))?;
        let (ops, items) = self.revoke_link_ops(&l, "dispositivos_web", now).await?;
        self.commit_with_revocations(ops, items).await?;
        Ok(())
    }
}

fn parse_claves(c: &ClavesDispositivo) -> Option<(String, String)> {
    Some((c.firma_ed25519.clone(), c.cifrado_x25519.clone()))
}
