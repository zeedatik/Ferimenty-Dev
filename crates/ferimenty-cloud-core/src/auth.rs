//! Cuentas web: registro, login en dos pasos con respuestas uniformes (H-09), sesiones y recuperacion.
//! La cuenta, el login y el cobro viven SOLO en la web (DD-13).

use crate::dto::*;
use crate::error::{ApiError, Code};
use crate::install::acceptance_rows;
use crate::ports::{Mail, MailKind};
use crate::ratelimit::NetId;
use crate::records::*;
use crate::service::Cloud;
use crate::store::{self, Cond};
use crate::time::{Instant, rfc3339};
use crate::util::*;
use std::collections::BTreeMap;

const COMMON_PASSWORDS: &[&str] = &[
    "password1234",
    "123456789012",
    "qwertyuiop12",
    "contrasena123",
    "passwordpassword",
    "iloveyou1234",
    "administrator1",
    "letmein123456",
    "welcome12345",
    "123456789abc",
];

pub fn normalize_email(s: &str) -> String {
    s.trim().to_lowercase()
}

pub fn valid_email(s: &str) -> bool {
    let Some((l, d)) = s.split_once('@') else {
        return false;
    };
    s.len() <= 254
        && !l.is_empty()
        && d.contains('.')
        && !d.starts_with('.')
        && !d.ends_with('.')
        && !s.chars().any(|c| c.is_whitespace() || c.is_control())
        && !d.contains('@')
}

pub fn valid_username(s: &str) -> bool {
    (3..=32).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'-')
}

#[derive(Debug, Clone)]
pub struct SessionCtx {
    pub cuenta_id: String,
    pub usuario: String,
    pub rol: String,
    pub sid_hash: String,
    pub expira_en: Instant,
}

impl Cloud {
    pub(crate) fn account_role<'a>(&self, account: &'a Account) -> &'a str {
        if !self.cfg.production_accounts {
            return &account.rol;
        }
        if account.estado == "activa"
            && account.correo_verificado_en.is_some()
            && self.cfg.admin_email.as_deref() == Some(account.correo.as_str())
        {
            "admin"
        } else {
            "usuario"
        }
    }

    pub(crate) fn has_domain_premium(&self, account: &Account) -> bool {
        self.cfg.production_accounts
            && account.estado == "activa"
            && account.correo_verificado_en.is_some()
            && account
                .correo
                .rsplit_once('@')
                .is_some_and(|(_, domain)| matches!(domain, "zeedatik.com" | "ferimenty.com"))
    }

    fn password_ok(&self, pw: &str, correo: &str, usuario: &str) -> bool {
        let n = pw.chars().count();
        n >= self.cfg.password_min_len
            && n <= 256
            && !COMMON_PASSWORDS.contains(&pw.to_lowercase().as_str())
            && pw.to_lowercase() != correo
            && pw.to_lowercase() != usuario
    }

    fn mail(&self, to: &str, kind: MailKind, vars: &[(&str, &str)], idem: String) {
        let vars: BTreeMap<String, String> = vars
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        // Anti-enumeracion: el resultado del envio nunca cambia la respuesta.
        let _ = self.mailer.enqueue(Mail {
            to: to.into(),
            kind,
            lang: "es",
            vars,
            idem,
        });
    }

    async fn account_by_email(&self, correo: &str) -> Result<Option<Account>, ApiError> {
        let Some(id) = store::lookup(self.store.as_ref(), &format!("correo:{correo}")).await?
        else {
            return Ok(None);
        };
        Ok(store::load::<Account>(self.store.as_ref(), &id).await?)
    }

    /// `POST /v1/web/registro`: respuesta uniforme exista o no el correo (AUT-06).
    pub async fn web_registro(&self, net: &NetId, b: WebRegistro) -> Result<(), ApiError> {
        let now = self.clock.now();
        self.hit_net("registro", net, self.cfg.rates.registro_red)
            .await?;
        let correo = normalize_email(&b.correo);
        if !valid_email(&correo)
            || !valid_username(&b.usuario)
            || !self.password_ok(&b.contrasena, &correo, &b.usuario)
        {
            return Err(ApiError::validation());
        }
        let docs = self.legal.require("registro", &b.aceptaciones)?;
        // El hash se calcula SIEMPRE (mismo costo exista o no la cuenta).
        let phc = self.hasher.hash(&b.contrasena).await;
        let id = random_hex(self.rng.as_ref(), 12);
        let accs = acceptance_rows(self, "cuenta", &id, "registro", &docs, None, now).await?;
        let acc = Account {
            id: id.clone(),
            usuario: b.usuario.clone(),
            correo: correo.clone(),
            estado: "pendiente_verificacion".into(),
            rol: "usuario".into(),
            creado_en: now,
            correo_verificado_en: None,
            riesgo: false,
            v: 0,
        };
        let cred = Credential {
            cuenta_id: id.clone(),
            phc,
            actualizado_en: now,
            v: 0,
        };
        let mut ops = vec![
            store::ins(&acc),
            store::ins(&cred),
            store::reserve(&format!("correo:{correo}"), &id),
            store::reserve(&format!("usuario:{}", b.usuario), &id),
        ];
        ops.extend(accs.iter().map(store::ins));
        match self.store.transact(ops).await {
            Ok(()) => self.audit("registro", &id[..8], &[]).await,
            Err(e) if e.is_duplicate() => {} // respuesta identica
            Err(e) => return Err(e.into()),
        }
        Ok(())
    }

    /// `POST /v1/web/login/paso1`. Estado, cuerpo y cabeceras identicos para cuenta existente,
    /// inexistente, bloqueada o limitada por cuenta; solo el limite de RED da 429 (H-09).
    pub async fn web_login1(&self, net: &NetId, b: LoginPaso1) -> Result<LoginDesafio, ApiError> {
        let now = self.clock.now();
        self.hit_net("login1", net, self.cfg.rates.login1_red)
            .await?;
        if b.contrasena.chars().count() > 256 || b.correo.len() > 254 {
            return Err(ApiError::validation());
        }
        let correo = normalize_email(&b.correo);
        let acc = self.account_by_email(&correo).await?;
        let cred = match &acc {
            Some(a) => store::load::<Credential>(self.store.as_ref(), &a.id).await?,
            None => None,
        };
        let pw_ok = self
            .hasher
            .verify(&b.contrasena, cred.as_ref().map(|c| c.phc.as_str()))
            .await;
        let desafio_id = random_hex(self.rng.as_ref(), 16);
        let mut deliver = false;
        if let Some(a) = &acc {
            let state_ok = matches!(a.estado.as_str(), "pendiente_verificacion" | "activa");
            let rule = self.cfg.rates.login1_cuenta;
            let fails = self.peek("login1_f", &a.id, rule).await?;
            let under = fails < rule.limit;
            deliver = pw_ok && state_ok && under;
            if !pw_ok && under {
                self.count_hit("login1_f", &a.id, rule).await?;
            }
        }
        if !pw_ok {
            self.record_net_failure(net).await?;
        }
        if deliver {
            let a = acc.expect("cuenta");
            let code = random_digits(self.rng.as_ref(), 8);
            let ch = LoginChallenge {
                desafio_id: desafio_id.clone(),
                cuenta_id: a.id.clone(),
                code_mac: hmac_hex(
                    &self.keys.derive("login-code"),
                    &[desafio_id.as_bytes(), code.as_bytes()],
                ),
                intentos: 0,
                expira_en: now + self.cfg.login_code_ttl_secs,
                usado: false,
                purgar_en: now + self.cfg.login_code_ttl_secs + 3_600,
                v: 0,
            };
            self.store.transact(vec![store::ins(&ch)]).await?;
            self.mail(
                &a.correo,
                MailKind::LoginCode,
                &[("codigo", &code)],
                format!("login:{desafio_id}"),
            );
        }
        Ok(LoginDesafio {
            desafio_id,
            mensaje: MENSAJE_LOGIN.into(),
        })
    }

    /// `POST /v1/web/login/paso2`: devuelve el identificador opaco de sesion (cookie) y la sesion.
    pub async fn web_login2(
        &self,
        net: &NetId,
        b: LoginPaso2,
    ) -> Result<(String, Sesion), ApiError> {
        let now = self.clock.now();
        self.hit_net("login2", net, self.cfg.rates.login2_red)
            .await?;
        if !is_hex(&b.desafio_id, 32)
            || b.codigo.len() != 8
            || !b.codigo.bytes().all(|c| c.is_ascii_digit())
        {
            return Err(ApiError::validation());
        }
        let fail = || ApiError::new(Code::NoAutenticado);
        let Some(mut ch) =
            store::load::<LoginChallenge>(self.store.as_ref(), &b.desafio_id).await?
        else {
            self.record_net_failure(net).await?;
            return Err(fail());
        };
        if ch.usado || now > ch.expira_en || ch.intentos >= self.cfg.login_code_attempts {
            return Err(fail());
        }
        ch.intentos += 1;
        let good = ct_eq(
            hmac_hex(
                &self.keys.derive("login-code"),
                &[b.desafio_id.as_bytes(), b.codigo.as_bytes()],
            )
            .as_bytes(),
            ch.code_mac.as_bytes(),
        );
        if good {
            ch.usado = true;
        }
        if self.store.transact(vec![store::put(&ch)]).await.is_err() {
            return Err(fail()); // carrera: otro intento gano
        }
        if !good {
            self.record_net_failure(net).await?;
            return Err(fail());
        }
        let mut acc = store::load::<Account>(self.store.as_ref(), &ch.cuenta_id)
            .await?
            .ok_or_else(fail)?;
        if !matches!(acc.estado.as_str(), "pendiente_verificacion" | "activa") {
            return Err(fail());
        }
        if acc.estado == "pendiente_verificacion" {
            // El codigo recibido por correo prueba la posesion del buzon (AUT-05).
            acc.estado = "activa".into();
            acc.correo_verificado_en = Some(now);
        }
        // Identificador nuevo en cada login (anti-fijacion).
        let sid = random_token(self.rng.as_ref());
        let role = self.account_role(&acc).to_owned();
        let (abs, _) = self.session_limits(&role);
        let s = WebSession {
            sid_hash: sha256_hex(sid.as_bytes()),
            cuenta_id: acc.id.clone(),
            rol: role.clone(),
            creada_en: now,
            ultimo_uso: now,
            expira_abs_en: now + abs,
            revocada: false,
            purgar_en: now + abs + 86_400,
            v: 0,
        };
        self.store
            .transact(vec![store::put(&acc), store::ins(&s)])
            .await?;
        self.audit("login_ok", &acc.id[..8], &[]).await;
        let ses = Sesion {
            autenticado: true,
            usuario: Some(acc.usuario),
            rol: Some(role),
            expira_en: Some(rfc3339(s.expira_abs_en)),
            csrf_token: Some(self.csrf_for(&s.sid_hash)),
        };
        Ok((sid, ses))
    }

    fn session_limits(&self, rol: &str) -> (i64, i64) {
        if rol == "admin" {
            (8 * 3_600, 3_600)
        } else {
            (self.cfg.session_abs_secs, self.cfg.session_idle_secs)
        }
    }

    pub fn csrf_for(&self, sid_hash: &str) -> String {
        b64url(&hmac_sha256(
            &self.keys.derive("csrf"),
            &[sid_hash.as_bytes()],
        ))
    }

    pub fn verify_csrf(&self, ctx: &SessionCtx, token: Option<&str>) -> Result<(), ApiError> {
        match token {
            Some(t) if ct_eq(t.as_bytes(), self.csrf_for(&ctx.sid_hash).as_bytes()) => Ok(()),
            _ => Err(ApiError::new(Code::Prohibido)),
        }
    }

    /// Autentica la cookie de sesion (hash en servidor, revocable, caducidad absoluta e inactividad).
    pub async fn authenticate_session(&self, sid: Option<&str>) -> Result<SessionCtx, ApiError> {
        let now = self.clock.now();
        let un = || ApiError::new(Code::NoAutenticado);
        let sid = sid.ok_or_else(un)?;
        let h = sha256_hex(sid.as_bytes());
        let mut s = store::load::<WebSession>(self.store.as_ref(), &h)
            .await?
            .ok_or_else(un)?;
        let (_, idle) = self.session_limits(&s.rol);
        if s.revocada || now >= s.expira_abs_en || now - s.ultimo_uso > idle {
            return Err(un());
        }
        let acc = store::load::<Account>(self.store.as_ref(), &s.cuenta_id)
            .await?
            .ok_or_else(un)?;
        let role = self.account_role(&acc).to_owned();
        if acc.estado != "activa" || (self.cfg.production_accounts && s.rol != role) {
            return Err(un());
        }
        if now - s.ultimo_uso > 60 {
            s.ultimo_uso = now;
            let _ = self.store.transact(vec![store::put(&s)]).await;
        }
        Ok(SessionCtx {
            cuenta_id: acc.id,
            usuario: acc.usuario,
            rol: role,
            sid_hash: h,
            expira_en: s.expira_abs_en,
        })
    }

    pub fn web_sesion(&self, c: &SessionCtx) -> Sesion {
        Sesion {
            autenticado: true,
            usuario: Some(c.usuario.clone()),
            rol: Some(c.rol.clone()),
            expira_en: Some(rfc3339(c.expira_en)),
            csrf_token: Some(self.csrf_for(&c.sid_hash)),
        }
    }

    pub async fn web_logout(&self, c: &SessionCtx) -> Result<(), ApiError> {
        if let Some(mut s) = store::load::<WebSession>(self.store.as_ref(), &c.sid_hash).await? {
            s.revocada = true;
            self.store.transact(vec![store::put(&s)]).await?;
        }
        Ok(())
    }

    /// `POST /v1/web/recuperar`: respuesta uniforme.
    pub async fn web_recuperar(&self, net: &NetId, b: Recuperar) -> Result<(), ApiError> {
        let now = self.clock.now();
        self.hit_net("recuperar", net, self.cfg.rates.recuperar_red)
            .await?;
        let correo = normalize_email(&b.correo);
        if !valid_email(&correo) {
            return Err(ApiError::validation());
        }
        if let Some(a) = self.account_by_email(&correo).await?
            && a.estado == "activa"
            && self
                .hit_silent("recuperar_c", &a.id, self.cfg.rates.recuperar_cuenta)
                .await?
        {
            self.enqueue_recovery(&a, now).await?;
        }
        Ok(())
    }

    pub(crate) async fn enqueue_recovery(&self, a: &Account, now: Instant) -> Result<(), ApiError> {
        let token = random_token(self.rng.as_ref());
        let t = OneTimeToken {
            token_hash: sha256_hex(token.as_bytes()),
            kind: "recuperar".into(),
            cuenta_id: a.id.clone(),
            expira_en: now + self.cfg.recovery_ttl_secs,
            usado: false,
            purgar_en: now + self.cfg.recovery_ttl_secs + 86_400,
            v: 0,
        };
        self.store.transact(vec![store::ins(&t)]).await?;
        self.mail(
            &a.correo,
            MailKind::Recovery,
            &[("token", &token)],
            format!("rec:{}", t.token_hash),
        );
        Ok(())
    }

    /// `POST /v1/web/recuperar/confirmar`: revoca TODAS las sesiones y vinculos de la cuenta (AUT-04).
    pub async fn web_recuperar_confirmar(
        &self,
        net: &NetId,
        b: RecuperarConfirmar,
    ) -> Result<(), ApiError> {
        let now = self.clock.now();
        self.hit_net("recuperar_conf", net, self.cfg.rates.recuperar_conf_red)
            .await?;
        if b.token.is_empty() || b.token.len() > 200 {
            return Err(ApiError::validation());
        }
        let gone = || ApiError::new(Code::Gone);
        let mut t =
            store::load::<OneTimeToken>(self.store.as_ref(), &sha256_hex(b.token.as_bytes()))
                .await?
                .ok_or_else(gone)?;
        if t.usado || now > t.expira_en || t.kind != "recuperar" {
            return Err(gone());
        }
        let acc = store::load::<Account>(self.store.as_ref(), &t.cuenta_id)
            .await?
            .filter(|account| account.estado == "activa")
            .ok_or_else(gone)?;
        if !self.password_ok(&b.contrasena_nueva, &acc.correo, &acc.usuario) {
            return Err(ApiError::validation());
        }
        let phc = self.hasher.hash(&b.contrasena_nueva).await;
        let mut cred = store::load::<Credential>(self.store.as_ref(), &acc.id)
            .await?
            .ok_or_else(gone)?;
        cred.phc = phc;
        cred.actualizado_en = now;
        t.usado = true;
        let (mut ops, items) = self
            .revoke_account_access(&acc.id, "cambio_credenciales", now)
            .await?;
        ops.push(store::put(&cred));
        ops.push(store::put(&t));
        self.commit_with_revocations(ops, items)
            .await
            .map_err(|e| {
                if e.code == Code::Mantenimiento {
                    e
                } else {
                    gone()
                }
            })?;
        self.mail(
            &acc.correo,
            MailKind::PasswordChanged,
            &[],
            format!("pwd:{}:{now}", acc.id),
        );
        self.audit("contrasena_cambiada", &acc.id[..8], &[]).await;
        Ok(())
    }

    /// `POST /v1/aceptaciones` (reaceptacion): solo la version vigente exacta.
    pub async fn aceptaciones_reaceptar(
        &self,
        c: &SessionCtx,
        b: AceptacionesEnvio,
    ) -> Result<(), ApiError> {
        let now = self.clock.now();
        self.hit_subject("aceptar", &c.cuenta_id, self.cfg.rates.web_cuenta_escritura)
            .await?;
        let docs = self.legal.require("reaceptacion", &b.aceptaciones)?;
        let rows = acceptance_rows(
            self,
            "cuenta",
            &c.cuenta_id,
            "reaceptacion",
            &docs,
            None,
            now,
        )
        .await?;
        self.store
            .transact(rows.iter().map(store::ins).collect())
            .await?;
        Ok(())
    }

    pub async fn legal_vigentes(
        &self,
        net: &NetId,
        momento: &str,
        idioma: Option<&str>,
    ) -> Result<Vec<DocumentoVigente>, ApiError> {
        self.hit_net("legal", net, self.cfg.rates.legal_red).await?;
        if !crate::legal::MOMENTOS.contains(&momento)
            || idioma.is_some_and(|i| i != "es" && i != "en")
        {
            return Err(ApiError::validation());
        }
        Ok(self.legal.vigentes(momento, idioma))
    }

    /// Cuenta -> numero de dispositivos vinculados activos.
    pub(crate) async fn active_links(&self, cuenta_id: &str) -> Result<Vec<AppLink>, ApiError> {
        Ok(store::find::<AppLink>(
            self.store.as_ref(),
            &[
                Cond::eq("cuenta_id", cuenta_id),
                Cond::eq("estado", "activo"),
            ],
            None,
            50,
        )
        .await?)
    }
}
