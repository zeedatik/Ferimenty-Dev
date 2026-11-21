//! Autenticacion del dispositivo: prueba de posesion FPP1 (H-05) y operacion idempotente.

use crate::error::{ApiError, Code};
use crate::records::{Device, Installation, OpRecord};
use crate::service::Cloud;
use crate::store::{self};
use crate::util::{b64url_decode, is_hex, is_uuid, sha256_hex};
use ed25519_dalek::VerifyingKey;
use ferimenty_licensing::possession::{Expected, device_kid, verify_possession};

/// Peticion tal como llego (el adaptador HTTP la arma sin interpretar nada).
#[derive(Debug, Clone)]
pub struct DeviceRequest<'a> {
    pub method: &'a str,
    /// Ruta + query literal (`/v1/tickets?x=1`), sin esquema ni host.
    pub path_and_query: &'a str,
    pub body: &'a [u8],
    pub op_id: Option<&'a str>,
    pub signature: Option<&'a str>,
}

/// `dest` de FPP1 (P-1): host de la API en minusculas + ruta + query literal, sin esquema.
pub fn build_dest(api_host: &str, path_and_query: &str) -> String {
    format!("{}{}", api_host.to_ascii_lowercase(), path_and_query)
}

#[derive(Debug, Clone)]
pub struct DeviceCtx {
    pub kid: String,
    pub did: String,
    pub pk: VerifyingKey,
    pub op_id: String,
    pub installation: Installation,
}

impl DeviceCtx {
    /// Sujeto de cuotas y licencias: la cuenta si la instalacion ya se vinculo alguna vez (H-07),
    /// si no, la instalacion.
    pub fn subject(&self) -> (&'static str, String) {
        match &self.installation.cuenta_id {
            Some(c) => ("cuenta", c.clone()),
            None => ("instalacion", self.installation.install_id.clone()),
        }
    }
}

pub fn parse_pk(b64: &str) -> Option<VerifyingKey> {
    let b: [u8; 32] = b64url_decode(b64)?.try_into().ok()?;
    VerifyingKey::from_bytes(&b).ok()
}

fn kid_of_token(token: &str) -> Option<&str> {
    let mut it = token.split('.');
    let (magic, kid) = (it.next()?, it.next()?);
    (magic == "FPP1" && kid.len() == 20 && kid.starts_with("dev-") && is_hex(&kid[4..], 16))
        .then_some(kid)
}

impl Cloud {
    /// Para un dispositivo ya registrado (kid en el token).
    pub async fn authenticate_device(
        &self,
        req: &DeviceRequest<'_>,
    ) -> Result<DeviceCtx, ApiError> {
        let token = req.signature.ok_or(ApiError::new(Code::FirmaInvalida))?;
        let kid = kid_of_token(token).ok_or(ApiError::new(Code::FirmaInvalida))?;
        let device = store::load::<Device>(self.store.as_ref(), kid)
            .await?
            .ok_or(ApiError::new(Code::FirmaInvalida))?;
        let pk = parse_pk(&device.clave_ed25519).ok_or(ApiError::new(Code::FirmaInvalida))?;
        let inst = store::load::<Installation>(self.store.as_ref(), &device.install_id)
            .await?
            .ok_or(ApiError::new(Code::FirmaInvalida))?;
        match inst.estado.as_str() {
            "activa" => {}
            "eliminada" => return Err(ApiError::new(Code::InstalacionEliminada)),
            _ => return Err(ApiError::new(Code::LicenciaRevocada)),
        }
        let (did, kid, op_id) = self.verify_with_key(&pk, req).await?;
        let ctx = DeviceCtx {
            kid,
            did,
            pk,
            op_id,
            installation: inst,
        };
        self.touch_installation(&ctx).await;
        Ok(ctx)
    }

    /// Para el alta: la clave publica viene en el cuerpo (aun no hay dispositivo registrado).
    pub async fn verify_with_key(
        &self,
        pk: &VerifyingKey,
        req: &DeviceRequest<'_>,
    ) -> Result<(String, String, String), ApiError> {
        let now = self.clock.now();
        let op_id = match req.op_id {
            Some(o) if is_uuid(o) => o,
            _ => return Err(ApiError::validation()),
        };
        let token = req.signature.ok_or(ApiError::new(Code::FirmaInvalida))?;
        let dest = build_dest(&self.cfg.api_host, req.path_and_query);
        let expected = Expected {
            method: req.method,
            dest: &dest,
            body: req.body,
            op_id,
        };
        let proof = verify_possession(token, pk, &expected, now)
            .map_err(|_| ApiError::new(Code::PosesionInvalida))?;
        let did = proof.did;
        if device_kid(&did) != proof.kid {
            return Err(ApiError::new(Code::PosesionInvalida));
        }
        self.check_operation(&did, op_id, req).await?;
        Ok((did, proof.kid, op_id.to_string()))
    }

    /// Misma operacion con otro metodo, destino o cuerpo -> 409 `operacion_distinta`.
    async fn check_operation(
        &self,
        did: &str,
        op_id: &str,
        req: &DeviceRequest<'_>,
    ) -> Result<(), ApiError> {
        let now = self.clock.now();
        let dest = build_dest(&self.cfg.api_host, req.path_and_query);
        let body_sha = sha256_hex(req.body);
        let key = format!("{did}:{op_id}");
        let same = |r: &OpRecord, expected: &OpRecord| {
            r.method == expected.method
                && r.dest == expected.dest
                && r.body_sha256 == expected.body_sha256
        };
        let rec = OpRecord {
            key: key.clone(),
            method: req.method.to_string(),
            dest,
            body_sha256: body_sha,
            creado_en: now,
            purgar_en: now + 48 * 3_600,
            v: 0,
        };
        match self.store.transact(vec![store::ins(&rec)]).await {
            Ok(()) => Ok(()),
            Err(e) if e.is_duplicate() => {
                // Carrera: gano otra peticion con la misma operacion; se compara con lo guardado.
                let r = store::load::<OpRecord>(self.store.as_ref(), &key)
                    .await?
                    .ok_or_else(ApiError::unavailable)?;
                if same(&r, &rec) {
                    Ok(())
                } else {
                    Err(ApiError::new(Code::OperacionDistinta))
                }
            }
            Err(e) => Err(e.into()),
        }
    }

    async fn touch_installation(&self, ctx: &DeviceCtx) {
        let today = crate::time::day_of(self.clock.now());
        if ctx.installation.ultimo_uso_dia != today {
            let mut i = ctx.installation.clone();
            i.ultimo_uso_dia = today;
            let _ = self.store.transact(vec![store::put(&i)]).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dest_is_lowercase_host_plus_literal_path() {
        assert_eq!(
            build_dest("API.Ferimenty.TEST", "/v1/tickets?b=2&a=1"),
            "api.ferimenty.test/v1/tickets?b=2&a=1"
        );
    }

    #[test]
    fn kid_extraction() {
        assert_eq!(
            kid_of_token("FPP1.dev-0123456789abcdef.x.y"),
            Some("dev-0123456789abcdef")
        );
        assert_eq!(kid_of_token("FRL1.dev-0123456789abcdef.x.y"), None);
        assert_eq!(kid_of_token("FPP1.dev-0123456789ABCDEF.x.y"), None);
        assert_eq!(kid_of_token("FPP1.svc-2026-11.x.y"), None);
    }
}
