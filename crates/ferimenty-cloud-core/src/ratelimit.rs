//! Limites de tasa y bloqueo temporal por HMAC de IP y por sujeto (18 §10.2, DD-5, H-09).
//!
//! - La IP nunca se guarda: solo `HMAC(sal del dia, IP truncada)` (IPv4 /32, IPv6 /56).
//! - Los contadores viven en `senales_tmp` (sobreviven a un reinicio) con caducidad corta.
//! - `hit_net` es el UNICO limite que puede producir 429 en el login; los de cuenta son silenciosos.

use crate::config::Rule;
use crate::error::ApiError;
use crate::records::Block;
use crate::service::Cloud;
use crate::store::{self, Expect, Op};
use crate::time::Instant;
use crate::util::hmac_hex;
use ferimenty_licensing::time::day_index;
use std::net::IpAddr;

/// Identificador de red: HMAC truncado de la IP con sal rotativa de 24 h.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct NetId(pub String);

impl NetId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// IPv4 completa; IPv6 truncada a /56.
pub fn truncate_ip(ip: IpAddr) -> Vec<u8> {
    match ip {
        IpAddr::V4(a) => a.octets().to_vec(),
        IpAddr::V6(a) => {
            if let Some(v4) = a.to_ipv4_mapped() {
                return v4.octets().to_vec();
            }
            a.octets()[..7].to_vec()
        }
    }
}

impl Cloud {
    /// `NetId` del dia de `now` (la sal rota cada dia UTC: no enlaza entre dias).
    pub fn net_id(&self, ip: IpAddr, now: Instant) -> NetId {
        let key = self.keys.derive("ip-hmac");
        let salt = format!("salt/{}", day_index(now));
        let h = hmac_hex(&key, &[salt.as_bytes(), &truncate_ip(ip)]);
        NetId(h[..32].to_string())
    }

    fn window(now: Instant, rule: Rule) -> (Instant, Instant) {
        let start = now - now.rem_euclid(rule.window_s);
        (start, start + rule.window_s)
    }

    /// Incrementa el contador `event` del sujeto y devuelve `(cuenta, segundos hasta el fin)`.
    pub async fn count_hit(
        &self,
        event: &str,
        who: &str,
        rule: Rule,
    ) -> Result<(i64, i64), ApiError> {
        let now = self.clock.now();
        let (start, end) = Self::window(now, rule);
        let id = format!("ctr:{event}:{who}:{start}");
        let n = self.store.incr("senales_tmp", &id, 1, end + 3_600).await?;
        Ok((n, (end - now).max(1)))
    }

    /// Limite de RED: sobre el limite responde 429 con `Retry-After`. Se evalua antes de consultar cuentas.
    pub async fn hit_net(&self, event: &str, net: &NetId, rule: Rule) -> Result<(), ApiError> {
        self.check_block(net).await?;
        let (n, wait) = self.count_hit(event, net.as_str(), rule).await?;
        if n > rule.limit {
            return Err(ApiError::rate_limited(wait as u64));
        }
        Ok(())
    }

    /// Limite por sujeto con 429 visible (dispositivo, vinculo, cuenta autenticada).
    pub async fn hit_subject(&self, event: &str, who: &str, rule: Rule) -> Result<(), ApiError> {
        let (n, wait) = self.count_hit(event, who, rule).await?;
        if n > rule.limit {
            return Err(ApiError::rate_limited(wait as u64));
        }
        Ok(())
    }

    /// Limite SILENCIOSO (por cuenta): devuelve `false` si se excedio; nunca cambia la respuesta.
    pub async fn hit_silent(&self, event: &str, who: &str, rule: Rule) -> Result<bool, ApiError> {
        let (n, _) = self.count_hit(event, who, rule).await?;
        Ok(n <= rule.limit)
    }

    /// Cuenta actual sin incrementar (decide si ya se agoto un limite de fallos).
    pub async fn peek(&self, event: &str, who: &str, rule: Rule) -> Result<i64, ApiError> {
        let now = self.clock.now();
        let (start, _) = Self::window(now, rule);
        let id = format!("ctr:{event}:{who}:{start}");
        Ok(self
            .store
            .get("senales_tmp", &id)
            .await?
            .and_then(|d| d.get("n").and_then(|n| n.as_i64()))
            .unwrap_or(0))
    }

    /// Bloqueo temporal de red vigente -> 429.
    pub async fn check_block(&self, net: &NetId) -> Result<(), ApiError> {
        let now = self.clock.now();
        if let Some(b) =
            store::load::<Block>(self.store.as_ref(), &format!("blk:{}", net.as_str())).await?
            && b.hasta > now
        {
            return Err(ApiError::rate_limited((b.hasta - now) as u64));
        }
        Ok(())
    }

    /// Registra un fallo de red; al alcanzar el umbral por hora bloquea 1 h y, si reincide, 24 h
    /// (tope; nunca permanente).
    pub async fn record_net_failure(&self, net: &NetId) -> Result<(), ApiError> {
        let rule = Rule {
            limit: self.cfg.ip_block_fail_threshold,
            window_s: 3_600,
        };
        let (n, _) = self.count_hit("fallos", net.as_str(), rule).await?;
        if n < rule.limit {
            return Ok(());
        }
        let now = self.clock.now();
        let key = format!("blk:{}", net.as_str());
        let prev = store::load::<Block>(self.store.as_ref(), &key).await?;
        let nivel = prev.as_ref().map(|b| b.nivel + 1).unwrap_or(1);
        let dur = if nivel > 1 {
            self.cfg.ip_block_repeat_secs
        } else {
            self.cfg.ip_block_secs
        };
        // Un bloqueo vigente no se extiende (evita que la victima de un atacante quede bloqueada de continuo).
        if prev.as_ref().is_some_and(|b| b.hasta > now) {
            return Ok(());
        }
        let b = Block {
            key,
            hasta: now + dur,
            nivel,
            purgar_en: now + dur + self.cfg.ip_block_repeat_secs,
            v: prev.map(|p| p.v).unwrap_or(0),
        };
        let op = if b.v == 0 {
            Op::Put {
                coll: "senales_tmp",
                id: b.key.clone(),
                doc: store::to_doc(&b),
                expect: Expect::Any,
            }
        } else {
            store::put(&b)
        };
        // Si dos peticiones compiten, basta con que gane una.
        let _ = self.store.transact(vec![op]).await;
        Ok(())
    }
}
