//! Alta anonima de instalacion, eliminacion con recibo y constancia (H-08, DD-1).

use crate::device::{DeviceCtx, DeviceRequest, parse_pk};
use crate::dto::*;
use crate::error::{ApiError, Code};
use crate::legal::LegalDoc;
use crate::ratelimit::NetId;
use crate::records::*;
use crate::service::Cloud;
use crate::store::{self, Cond, Sort};
use crate::time::{Instant, day_of, rfc3339};
use crate::util::*;
use ed25519_dalek::{Signature, Verifier};
use ferimenty_licensing::possession::{device_id, device_kid};
use serde_json::json;
use sha2::{Digest, Sha256};

pub const EVIDENCE_RETENTION_SECS: i64 = 5 * 365 * 86_400;

/// Filas de aceptacion encadenadas (`hash_prev` -> `hash`) para un sujeto. Sin IP.
pub(crate) async fn acceptance_rows(
    c: &Cloud,
    sujeto_tipo: &str,
    sujeto_id: &str,
    accion: &str,
    docs: &[LegalDoc],
    ctx: Option<serde_json::Value>,
    now: Instant,
) -> Result<Vec<Acceptance>, ApiError> {
    let last = store::find::<Acceptance>(
        c.store.as_ref(),
        &[
            Cond::eq("sujeto_tipo", sujeto_tipo),
            Cond::eq("sujeto_id", sujeto_id),
        ],
        Some(Sort {
            field: "seq",
            desc: true,
        }),
        1,
    )
    .await?
    .pop();
    let (mut seq, mut prev) = last.map(|l| (l.seq, l.hash)).unwrap_or((0, "0".repeat(64)));
    let momento = rfc3339(now);
    let mut out = Vec::new();
    for d in docs {
        seq += 1;
        let hash = sha256_hex(
            format!(
                "{prev}|{sujeto_tipo}|{sujeto_id}|{}|{}|{}|{}|{accion}|{momento}",
                d.codigo, d.version, d.idioma, d.sha256
            )
            .as_bytes(),
        );
        out.push(Acceptance {
            id: random_hex(c.rng.as_ref(), 12),
            sujeto_tipo: sujeto_tipo.into(),
            sujeto_id: sujeto_id.into(),
            seq,
            documento_codigo: d.codigo.clone(),
            version: d.version.clone(),
            idioma: d.idioma.clone(),
            sha256: d.sha256.clone(),
            accion: accion.into(),
            momento: momento.clone(),
            ctx: ctx.clone(),
            hash_prev: prev.clone(),
            hash: hash.clone(),
            v: 0,
        });
        prev = hash;
    }
    Ok(out)
}

fn pow_ok(desafio: &str, solucion: &str, bits: u32) -> bool {
    let h = Sha256::digest(format!("{desafio}:{solucion}").as_bytes());
    let mut left = bits;
    for b in h.iter() {
        if left == 0 {
            return true;
        }
        let z = b.leading_zeros();
        if left >= 8 {
            if z < 8 {
                return false;
            }
            left -= 8;
        } else {
            return z >= left;
        }
    }
    left == 0
}

/// Desafio de la prueba de trabajo del alta: `<install_id>:<dia UTC>` (hoy o ayer). Propuesta: el
/// OpenAPI no define un endpoint de desafios (ver CLOUD-FASE1.md).
pub fn pow_challenge(install_id: &str, day: &str) -> String {
    format!("{install_id}:{day}")
}

impl Cloud {
    pub async fn alta_instalacion(
        &self,
        net: &NetId,
        req: &DeviceRequest<'_>,
        body: AltaInstalacion,
    ) -> Result<(u16, AltaRespuesta), ApiError> {
        let now = self.clock.now();
        if !is_hex(&body.install_id, 32) || body.integridad.build_id.len() > 64 {
            return Err(ApiError::validation());
        }
        let pk = parse_pk(&body.claves.firma_ed25519).ok_or_else(ApiError::validation)?;
        let xk = b64url_decode(&body.claves.cifrado_x25519)
            .filter(|b| b.len() == 32)
            .ok_or_else(ApiError::validation)?;
        let did = device_id(&pk);
        let kid = device_kid(&did);
        // Posesion de la clave del cuerpo (FPP1 sobre la peticion real).
        self.verify_with_key(&pk, req).await?;
        self.check_build(&body.integridad.build_id)?;

        // Reintento idempotente / conflictos ANTES de contar la alta nueva.
        if let Some(inst) =
            store::load::<Installation>(self.store.as_ref(), &body.install_id).await?
        {
            if inst.estado == "eliminada" {
                return Err(ApiError::new(Code::InstalacionEliminada));
            }
            if inst.did != did {
                return Err(ApiError::new(Code::ClaveDiscordante));
            }
            let (_, lic) = self.current_or_new_license(&inst, now).await?;
            return Ok((
                200,
                AltaRespuesta {
                    install_id: inst.install_id,
                    estado: "activa".into(),
                    creada: false,
                    licencia: lic,
                    recibo_aceptacion_hash: None,
                },
            ));
        }
        self.hit_net("alta", net, self.cfg.rates.alta_red)
            .await
            .map_err(|e| {
                if e.code == Code::LimiteTasa && e.retry_after_s.is_some() {
                    ApiError::new(Code::LimiteAltas).retry_after(e.retry_after_s.unwrap_or(1))
                } else {
                    e
                }
            })?;
        // Prueba de trabajo (hoy o ayer UTC).
        let hoy = day_of(now);
        let ayer = day_of(now - 86_400);
        let sol = &body.prueba_trabajo;
        let ok_pow = [hoy, ayer].iter().any(|d| {
            sol.desafio == pow_challenge(&body.install_id, d)
                && pow_ok(&sol.desafio, &sol.solucion, self.cfg.pow_bits)
        });
        if !ok_pow {
            return Err(ApiError::validation());
        }
        let docs = self.legal.require("instalacion", &body.aceptaciones)?;
        let accs = acceptance_rows(
            self,
            "instalacion",
            &body.install_id,
            "instalacion",
            &docs,
            None,
            now,
        )
        .await?;
        let inst = Installation {
            install_id: body.install_id.clone(),
            did: did.clone(),
            kid: kid.clone(),
            clave_ed25519: body.claves.firma_ed25519.clone(),
            clave_x25519: body.claves.cifrado_x25519.clone(),
            clave_cifrado_hash: hex::encode(Sha256::digest(&xk)),
            estado: "activa".into(),
            creado_en: now,
            ultimo_uso_dia: day_of(now),
            build_id: body.integridad.build_id.clone(),
            aceptacion_ids: accs.iter().map(|a| a.id.clone()).collect(),
            cuenta_id: None,
            migracion: None,
            eliminada_en: None,
            constancia_hash: None,
            hash_cadena_final: None,
            purgar_en: None,
            v: 0,
        };
        let dev = Device {
            kid,
            did: did.clone(),
            install_id: inst.install_id.clone(),
            clave_ed25519: inst.clave_ed25519.clone(),
            v: 0,
        };
        let (rec, lic) = self.build_license(&inst, None, now).await?;
        let mut ops = vec![
            store::ins(&inst),
            store::ins(&dev),
            store::reserve(&format!("did:{did}"), &inst.install_id),
            store::ins(&rec),
        ];
        let last_hash = accs.last().map(|a| a.hash.clone());
        ops.extend(accs.iter().map(store::ins));
        match self.store.transact(ops).await {
            Ok(()) => {}
            Err(e) if e.is_duplicate() => return Err(ApiError::new(Code::ClaveDiscordante)),
            Err(e) => return Err(e.into()),
        }
        self.audit("instalacion_alta", &inst.install_id[..8], &[])
            .await;
        Ok((
            201,
            AltaRespuesta {
                install_id: inst.install_id,
                estado: "activa".into(),
                creada: true,
                licencia: lic,
                recibo_aceptacion_hash: last_hash,
            },
        ))
    }

    pub(crate) fn check_build(&self, build_id: &str) -> Result<(), ApiError> {
        if let Some(list) = &self.cfg.allowed_builds
            && !list.iter().any(|b| b == build_id)
        {
            return Err(ApiError::new(Code::VersionObsoleta));
        }
        Ok(())
    }

    pub async fn eliminar_instalacion(
        &self,
        net: &NetId,
        ctx: &DeviceCtx,
        install_id: &str,
    ) -> Result<ReciboEliminacion, ApiError> {
        let now = self.clock.now();
        self.hit_net("eliminar", net, self.cfg.rates.eliminar_red)
            .await?;
        if install_id != ctx.installation.install_id {
            return Err(ApiError::new(Code::NoEncontrado));
        }
        let mut inst = ctx.installation.clone();
        let tickets = self.pending_installation_tickets(install_id).await?;
        let anulados = tickets.len() as u32;
        let mut ops = Vec::with_capacity(tickets.len());
        for mut ticket in tickets {
            // Al eliminar el sujeto, se anulan sus tickets pendientes sin reposición.
            ticket.estado = "anulado".into();
            ticket.terminal_en = Some(now);
            ticket.purgar_en = Some(now + self.cfg.ticket_retention_secs);
            ops.push(store::put(&ticket));
        }
        // Vinculos y licencias premium del dispositivo.
        let (link_ops, items) = self
            .revoke_device_access(&ctx.did, install_id, "cierre_sesion", now)
            .await?;
        ops.extend(link_ops);
        let token = random_token(self.rng.as_ref());
        let constancia_hash = sha256_hex(token.as_bytes());
        let lap = LegalDoc::new(
            "instalacion_eliminada",
            "1",
            "es",
            "aceptacion",
            &[],
            "lapida",
        );
        let accs = acceptance_rows(
            self,
            "instalacion",
            install_id,
            "instalacion_eliminada",
            &[lap],
            Some(json!({"clave_publica_hash": inst.did, "constancia_hash": constancia_hash})),
            now,
        )
        .await?;
        let cadena = accs.last().map(|a| a.hash.clone()).unwrap_or_default();
        ops.extend(accs.iter().map(store::ins));
        inst.estado = "eliminada".into();
        inst.eliminada_en = Some(now);
        inst.constancia_hash = Some(constancia_hash);
        inst.hash_cadena_final = Some(cadena.clone());
        inst.clave_x25519 = String::new();
        inst.purgar_en = Some(now + EVIDENCE_RETENTION_SECS);
        ops.push(store::put(&inst));
        ops.push(store::del::<Device>(&ctx.kid));
        self.commit_with_revocations(ops, items).await?;
        self.audit(
            "instalacion_eliminada",
            &install_id[..8],
            &[("tickets_anulados", &anulados.to_string())],
        )
        .await;
        let hasta = now + EVIDENCE_RETENTION_SECS;
        let mut r = ReciboEliminacion {
            install_id: install_id.into(),
            eliminada_en: rfc3339(now),
            hash_cadena_aceptaciones: cadena,
            token_constancia: token,
            conservar_evidencia_hasta: rfc3339(hasta),
            tickets_anulados: anulados,
            firma: String::new(),
            kid: self.keys.kid.clone(),
        };
        r.firma = self.sign_blob(
            "recibo-eliminacion",
            &json!({
                "install_id": r.install_id, "eliminada_en": r.eliminada_en,
                "hash": r.hash_cadena_aceptaciones, "tickets": anulados,
            }),
        );
        Ok(r)
    }

    /// Firma de servicio sobre un JSON canonico con separacion de dominio (recibos y confirmaciones).
    pub(crate) fn sign_blob(&self, domain: &str, v: &serde_json::Value) -> String {
        use ed25519_dalek::Signer;
        let payload = ferimenty_licensing::canon::to_vec(v).unwrap_or_default();
        let mut msg = format!("ferimenty/{domain}/v1\n{}\n", self.keys.kid).into_bytes();
        msg.extend_from_slice(&payload);
        b64url(&self.keys.signing().sign(&msg).to_bytes())
    }

    pub async fn pedir_constancia(
        &self,
        net: &NetId,
        req: ConstanciaSolicitud,
    ) -> Result<serde_json::Value, ApiError> {
        let now = self.clock.now();
        self.hit_net("constancia", net, self.cfg.rates.constancia_red)
            .await?;
        if !is_hex(&req.install_id, 32) {
            return Err(ApiError::validation());
        }
        self.hit_subject(
            "constancia_i",
            &req.install_id,
            self.cfg.rates.constancia_sujeto,
        )
        .await?;
        let inst = store::load::<Installation>(self.store.as_ref(), &req.install_id)
            .await?
            .filter(|i| i.estado == "eliminada")
            .ok_or(ApiError::new(Code::NoEncontrado))?;
        let authed = if let Some(t) = &req.token_constancia {
            inst.constancia_hash
                .as_deref()
                .is_some_and(|h| ct_eq(h.as_bytes(), sha256_hex(t.as_bytes()).as_bytes()))
        } else if let (Some(pkb), Some(sig)) = (&req.clave_publica, &req.firma) {
            let pk = parse_pk(pkb);
            let sig = b64url_decode(sig)
                .and_then(|b| <[u8; 64]>::try_from(b).ok())
                .map(|b| Signature::from_bytes(&b));
            match (pk, sig) {
                (Some(pk), Some(sig)) => {
                    device_id(&pk) == inst.did
                        && pk
                            .verify(
                                format!("ferimenty/constancia/v1\n{}", inst.install_id).as_bytes(),
                                &sig,
                            )
                            .is_ok()
                }
                _ => false,
            }
        } else {
            return Err(ApiError::validation());
        };
        if !authed {
            return Err(ApiError::new(Code::NoAutenticado));
        }
        let filas = store::find::<Acceptance>(
            self.store.as_ref(),
            &[
                Cond::eq("sujeto_tipo", "instalacion"),
                Cond::eq("sujeto_id", req.install_id.as_str()),
            ],
            Some(Sort {
                field: "seq",
                desc: false,
            }),
            200,
        )
        .await?;
        let rows: Vec<_> = filas
            .iter()
            .map(|a| json!({"documento_codigo": a.documento_codigo, "version": a.version, "idioma": a.idioma,
                "sha256": a.sha256, "accion": a.accion, "momento": a.momento, "hash_prev": a.hash_prev, "hash": a.hash}))
            .collect();
        let cadena = inst.hash_cadena_final.clone().unwrap_or_default();
        let firma = self.sign_blob(
            "constancia",
            &json!({"install_id": inst.install_id, "hash": cadena, "n": rows.len() as i64}),
        );
        Ok(
            json!({"install_id": inst.install_id, "filas": rows, "hash_cadena": cadena, "emitida_en": rfc3339(now), "kid": self.keys.kid, "firma": firma}),
        )
    }
}
