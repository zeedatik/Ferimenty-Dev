//! Servicio de cuenta: estado local, alta de la instalación, licencia gratis, vínculo por código de dispositivo,
//! renovación, cierre de sesión y cuota. Implementa los puertos `Account` y `VideoQuota`.
//!
//! Regla de oro: la app funciona sin Cloud. Cualquier fallo de red o de verificación deja el estado como está
//! y la cuota sin aplicar; nunca bloquea al usuario ni lo obliga a nada.

use crate::cloud::{CloudClient, CloudError, Verified, format_rfc3339, parse_rfc3339};
use crate::identity::Identity;
use crate::quota;
use crate::state::Video3d;
use crate::state::{Saved, Store};
use async_trait::async_trait;
use ed25519_dalek::VerifyingKey;
use ferimenty_domain::{Clock, FerimentyError, ProjectId};
use ferimenty_licensing::keys::{TrustStore, open_keyset};
use ferimenty_licensing::license::{License, verify_license};
use ferimenty_licensing::possession::device_id;
use ferimenty_licensing::time::{day_index, day_string};
use ferimenty_licensing::types::Plan;
use ferimenty_ports::{Account, Quota3d, VideoQuota};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Origen compilado por omisión. El dominio aún no existe: mientras no haya llaves de confianza la app ni
/// siquiera intenta conectarse.
pub const DEFAULT_ORIGIN: &str = "https://ferimenty.com";
/// Clave pública raíz de producción embebida en el binario. `None` hasta la ceremonia de llaves (docs/18 Q12):
/// sin ella (y sin `[cloud] root_key`) no hay verificación posible y la app trabaja sin conexión con la cuenta.
pub const BUILT_IN_ROOT_KEY: Option<&str> = None;

const POW_BITS: [u32; 2] = [16, 20];

/// Abre una dirección en el navegador del sistema. La implementa `Host` en la raíz de composición.
#[async_trait]
pub trait BrowserOpener: Send + Sync {
    async fn open(&self, url: &str) -> bool;
}

/// Configuración ya resuelta (perfil + variables de entorno + valores compilados).
pub struct AccountSettings {
    /// Origen validado y sin barra final.
    pub origin: String,
    /// Interruptor de desarrollo: `false` = sin red y sin límites.
    pub enabled: bool,
    /// Llaves con las que se verifican las respuestas firmadas. Vacío = sin verificación posible.
    pub trust: TrustStore,
    /// Clave raíz, para aplicar y refrescar el conjunto de claves de servicio.
    pub root: Option<VerifyingKey>,
    /// `true` si `trust` ya incluye claves de servicio (no solo la raíz).
    pub keys_ready: bool,
    /// Identificador del build que se envía a Cloud (atestación de versión).
    pub build_id: String,
    /// `false` en pruebas: el sondeo del vínculo lo mueve el llamador con `poll_link_once`.
    pub auto_poll: bool,
}

impl AccountSettings {
    /// Resuelve origen, interruptor y llaves. `env` lee variables de entorno (se inyecta en pruebas).
    pub fn from_config(
        cfg: &ferimenty_config::CloudConfig,
        env: &dyn Fn(&str) -> Option<String>,
    ) -> Result<Self, String> {
        let clean = |v: Option<String>| v.map(|s| s.trim().to_owned()).filter(|s| !s.is_empty());
        let origin = clean(env("FERIMENTY_CLOUD_ORIGIN"))
            .or_else(|| cfg.origin.clone())
            .unwrap_or_else(|| DEFAULT_ORIGIN.to_owned());
        let (origin, _) = crate::cloud::parse_origin(&origin)?;
        let off = clean(env("FERIMENTY_CLOUD")).is_some_and(|v| {
            matches!(
                v.to_ascii_lowercase().as_str(),
                "off" | "0" | "false" | "no" | "apagado"
            )
        });
        let enabled = !off && cfg.enabled.unwrap_or(true);
        let root_hex = clean(env("FERIMENTY_CLOUD_ROOT_KEY"))
            .or_else(|| cfg.root_key.clone())
            .or_else(|| BUILT_IN_ROOT_KEY.map(str::to_owned));
        let root = match root_hex {
            Some(h) => Some(parse_root(&h)?),
            None => None,
        };
        let keyset_path = clean(env("FERIMENTY_CLOUD_KEYSET_FILE"))
            .map(std::path::PathBuf::from)
            .or_else(|| cfg.keyset_file.clone());
        let mut trust = TrustStore::new();
        let mut keys_ready = false;
        if let Some(root) = &root {
            trust = TrustStore::root_only(*root);
            if let Some(path) = keyset_path {
                let token = std::fs::read_to_string(&path).map_err(|e| {
                    format!("no pude leer el conjunto de claves {}: {e}", path.display())
                })?;
                trust
                    .apply_keyset(token.trim(), root, now_unix())
                    .map_err(|e| format!("conjunto de claves inválido: {e}"))?;
                keys_ready = true;
            }
        }
        Ok(Self {
            origin,
            enabled,
            trust,
            root,
            keys_ready,
            build_id: format!("ferimenty-{}", env!("CARGO_PKG_VERSION")),
            auto_poll: true,
        })
    }
}

fn parse_root(hex_key: &str) -> Result<VerifyingKey, String> {
    hex::decode(hex_key.trim())
        .ok()
        .and_then(|b| <[u8; 32]>::try_from(b).ok())
        .and_then(|b| VerifyingKey::from_bytes(&b).ok())
        .ok_or_else(|| "la clave raíz de Cloud debe ser Ed25519 en 64 caracteres hex".to_owned())
}

fn now_unix() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum LinkState {
    Pending,
    Linked,
    Expired,
    Failed,
}

impl LinkState {
    fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pendiente",
            Self::Linked => "vinculada",
            Self::Expired => "expirada",
            Self::Failed => "error",
        }
    }
}

struct Link {
    state: LinkState,
    code: String,
    expires_at: i64,
    device_code: String,
    interval: i64,
    /// Distingue vínculos sucesivos: un sondeo viejo no pisa a uno nuevo.
    generation: u64,
    failures: u32,
}

struct Inner {
    saved: Saved,
    trust: TrustStore,
    keys_ready: bool,
    link: Option<Link>,
    online: bool,
    identity: Option<Arc<Identity>>,
    generation: u64,
}

pub struct AccountService {
    origin: String,
    enabled: bool,
    root: Option<VerifyingKey>,
    build_id: String,
    auto_poll: bool,
    client: CloudClient,
    store: Store,
    clock: Arc<dyn Clock>,
    opener: Arc<dyn BrowserOpener>,
    /// ¿Aceptó la persona los documentos legales en el primer arranque?
    consent: Arc<dyn Fn() -> bool + Send + Sync>,
    inner: Mutex<Inner>,
    /// Serializa las operaciones de red que cambian el estado (alta, renovación, vínculo).
    net: tokio::sync::Mutex<()>,
}

type Fail = FerimentyError;

fn offline_message() -> String {
    "No hay conexión con tu cuenta ahora mismo. Puedes seguir usando Ferimenty sin cuenta; vuelve a intentarlo cuando haya internet.".into()
}

fn bad_request(path: &str, message: &str, hint: &str) -> Fail {
    FerimentyError::invalid("cuenta", path, message, hint)
}

impl AccountService {
    pub fn new(
        settings: AccountSettings,
        data_dir: &std::path::Path,
        clock: Arc<dyn Clock>,
        opener: Arc<dyn BrowserOpener>,
        consent: Arc<dyn Fn() -> bool + Send + Sync>,
    ) -> Result<Arc<Self>, String> {
        let client = CloudClient::new(&settings.origin)?;
        let store = Store::new(data_dir);
        let saved = store.load();
        let mut trust = settings.trust;
        let mut keys_ready = settings.keys_ready;
        if !keys_ready
            && let (Some(root), Some(token)) = (&settings.root, store.load_keyset())
            && trust.apply_keyset(&token, root, now_unix()).is_ok()
        {
            keys_ready = true;
        }
        Ok(Arc::new(Self {
            origin: settings.origin,
            enabled: settings.enabled,
            root: settings.root,
            build_id: settings.build_id,
            auto_poll: settings.auto_poll,
            client,
            store,
            clock,
            opener,
            consent,
            inner: Mutex::new(Inner {
                saved,
                trust,
                keys_ready,
                link: None,
                online: false,
                identity: None,
                generation: 0,
            }),
            net: tokio::sync::Mutex::new(()),
        }))
    }

    /// ¿Se puede hablar con Cloud? Con el interruptor apagado o sin llaves de confianza, no.
    pub fn network_possible(&self) -> bool {
        let g = self.inner.lock().unwrap();
        self.enabled && (self.root.is_some() || g.keys_ready)
    }

    // ---------------------------------------------------------------- tiempo y estado

    fn local_now(&self) -> i64 {
        self.clock.now().timestamp()
    }

    /// Hora estimada del servidor: reloj local más el último desfase verificado.
    pub fn server_now(&self) -> i64 {
        let off = self.inner.lock().unwrap().saved.desfase.unwrap_or(0);
        self.local_now() + off
    }

    fn persist(&self, saved: &Saved) {
        if let Err(e) = self.store.save(saved) {
            eprintln!("cuenta: no pude guardar el estado: {e}");
        }
    }

    fn update<R>(&self, f: impl FnOnce(&mut Inner) -> R) -> R {
        let mut g = self.inner.lock().unwrap();
        let r = f(&mut g);
        let snapshot = g.saved.clone();
        drop(g);
        self.persist(&snapshot);
        r
    }

    fn identity(&self) -> Result<Arc<Identity>, Fail> {
        let mut g = self.inner.lock().unwrap();
        if let Some(id) = &g.identity {
            return Ok(id.clone());
        }
        let id =
            Arc::new(Identity::load_or_create(self.store.dir()).map_err(|e| {
                FerimentyError::Internal(format!("identidad de la instalación: {e}"))
            })?);
        g.identity = Some(id.clone());
        Ok(id)
    }

    fn trust(&self) -> TrustStore {
        self.inner.lock().unwrap().trust.clone()
    }

    fn note_result<T>(&self, r: &Result<T, CloudError>) {
        let mut g = self.inner.lock().unwrap();
        match r {
            Ok(_) | Err(CloudError::Problem { .. }) => g.online = true,
            Err(e) if e.is_unreachable() => g.online = false,
            Err(_) => {}
        }
    }

    fn note_server_time(&self, t: Option<i64>) {
        if let Some(t) = t {
            let local = self.local_now();
            self.update(|g| {
                g.saved.desfase = Some(t - local);
                g.saved.ultimo_visto = Some(g.saved.ultimo_visto.unwrap_or(0).max(t));
            });
        }
    }

    // ---------------------------------------------------------------- red

    fn cloud(&self) -> Result<&CloudClient, Fail> {
        if self.network_possible() {
            Ok(&self.client)
        } else {
            Err(FerimentyError::Unavailable(offline_message()))
        }
    }

    /// Descarga el conjunto de claves de servicio (verificado con la raíz) si todavía no lo hay.
    async fn ensure_keys(&self) -> Result<(), CloudError> {
        if self.inner.lock().unwrap().keys_ready {
            return Ok(());
        }
        let Some(root) = self.root else {
            return Err(CloudError::Unverified("sin clave raíz".into()));
        };
        let result = async {
            let (status, bytes) = self.client.get_public("/v1/claves").await?;
            if status != 200 {
                return Err(CloudError::Problem {
                    status,
                    code: "claves".into(),
                });
            }
            let doc: Value =
                serde_json::from_slice(&bytes).map_err(|e| CloudError::Malformed(e.to_string()))?;
            let token = doc["fks1"]
                .as_str()
                .ok_or_else(|| CloudError::Malformed("falta fks1".into()))?
                .to_owned();
            let now = self.server_now();
            open_keyset(&token, &root, now).map_err(|e| CloudError::Unverified(e.to_string()))?;
            let mut g = self.inner.lock().unwrap();
            g.trust
                .apply_keyset(&token, &root, now)
                .map_err(|e| CloudError::Unverified(e.to_string()))?;
            g.keys_ready = true;
            drop(g);
            let _ = self.store.save_keyset(&token);
            Ok(())
        }
        .await;
        self.note_result(&result);
        result
    }

    async fn post(
        &self,
        path: &str,
        body: Option<&Value>,
        bearer: Option<&str>,
    ) -> Result<Verified, CloudError> {
        self.ensure_keys().await?;
        let identity = self
            .identity()
            .map_err(|e| CloudError::Malformed(e.to_string()))?;
        let trust = self.trust();
        let now = self.server_now();
        let result = self
            .client
            .post_signed(&identity, &trust, path, body, bearer, now)
            .await;
        self.note_result(&result);
        if let Ok(v) = &result {
            self.note_server_time(v.server_time);
        }
        result
    }

    fn require_consent(&self) -> Result<(), Fail> {
        if (self.consent)() {
            Ok(())
        } else {
            Err(bad_request(
                "/terminos",
                "Acepta primero los documentos legales del primer arranque.",
                "Abre el primer arranque y acepta los documentos.",
            ))
        }
    }

    fn describe(&self, e: &CloudError) -> Fail {
        match e {
            CloudError::Offline(_) | CloudError::Unverified(_) => {
                FerimentyError::Unavailable(offline_message())
            }
            CloudError::Problem { code, .. } => FerimentyError::Unavailable(match code.as_str() {
                "limite_altas" => "Hoy ya se registraron varios equipos desde tu red. Vuelve a intentarlo mañana; mientras tanto puedes seguir usando Ferimenty.".into(),
                "limite_tasa" => "Demasiados intentos seguidos. Espera unos minutos y vuelve a intentarlo.".into(),
                "aceptaciones_faltantes" => "Los documentos legales cambiaron. Vuelve a abrir el primer arranque para aceptarlos.".into(),
                "instalacion_eliminada" => "Esta instalación se eliminó de tu cuenta. Reinstala Ferimenty para empezar de nuevo.".into(),
                "version_obsoleta" => "Esta versión de Ferimenty ya no puede conectarse a tu cuenta. Actualiza la aplicación.".into(),
                "mantenimiento" => "Tu cuenta está en mantenimiento. Vuelve a intentarlo más tarde.".into(),
                _ => "Tu cuenta no pudo completar la operación ahora mismo. Vuelve a intentarlo más tarde.".into(),
            }),
            CloudError::Malformed(_) => {
                FerimentyError::Unavailable("La respuesta de tu cuenta no se entendió. Vuelve a intentarlo más tarde.".into())
            }
        }
    }

    // ---------------------------------------------------------------- alta y licencia

    async fn legal_acceptances(&self) -> Result<Vec<Value>, CloudError> {
        let (status, bytes) = self
            .client
            .get_public("/v1/legal/documentos/vigentes?momento=instalacion&idioma=es")
            .await?;
        if status != 200 {
            return Err(CloudError::Problem {
                status,
                code: "legal".into(),
            });
        }
        let docs: Vec<Value> =
            serde_json::from_slice(&bytes).map_err(|e| CloudError::Malformed(e.to_string()))?;
        Ok(docs
            .into_iter()
            .filter(|d| d["modo"] == "aceptacion")
            .map(|d| {
                json!({
                    "documento_codigo": d["documento_codigo"],
                    "version": d["version"],
                    "idioma": d["idioma"],
                    "sha256": d["sha256"],
                })
            })
            .collect())
    }

    /// Da de alta la instalación y guarda la licencia gratis. Solo si la persona aceptó los documentos.
    async fn register(&self) -> Result<(), Fail> {
        self.cloud()?;
        let _guard = self.net.lock().await;
        if self.inner.lock().unwrap().saved.registrada {
            return Ok(());
        }
        self.require_consent()?;
        self.ensure_keys().await.map_err(|e| self.describe(&e))?;
        let identity = self.identity()?;
        let accepted = self.legal_acceptances().await;
        self.note_result(&accepted);
        let accepted = accepted.map_err(|e| self.describe(&e))?;
        let day = day_string(day_index(self.server_now()));
        let challenge = format!("{}:{day}", identity.install_id);
        let mut last = None;
        for bits in POW_BITS {
            let solution = solve_pow(challenge.clone(), bits).await;
            let body = json!({
                "install_id": identity.install_id,
                "claves": identity.public_keys(),
                "aceptaciones": accepted,
                "integridad": {"build_id": self.build_id},
                "prueba_trabajo": {"desafio": challenge, "solucion": solution},
            });
            match self.post("/v1/instalaciones", Some(&body), None).await {
                Ok(reply) => {
                    let frl1 = reply.body["licencia"]["frl1"].as_str().unwrap_or_default();
                    self.adopt_license(frl1, &identity)?;
                    self.update(|g| g.saved.registrada = true);
                    return Ok(());
                }
                // Con una prueba de trabajo corta el servidor responde «validacion»: se reintenta más fuerte.
                Err(CloudError::Problem { status: 400, code }) if code == "validacion" => {
                    last = Some(CloudError::Problem { status: 400, code });
                }
                Err(e) => return Err(self.describe(&e)),
            }
        }
        Err(self.describe(&last.unwrap_or(CloudError::Malformed("alta".into()))))
    }

    /// Verifica la licencia recibida (firma, forma y dispositivo) y la guarda.
    fn adopt_license(&self, frl1: &str, identity: &Identity) -> Result<License, Fail> {
        let trust = self.trust();
        let now = self.server_now();
        let l = verify_license(frl1, &trust, now).map_err(|_| {
            FerimentyError::Unavailable("La licencia recibida no se pudo verificar.".into())
        })?;
        if l.cnf != device_id(&identity.verifying()) {
            return Err(FerimentyError::Unavailable(
                "La licencia recibida no corresponde a este equipo.".into(),
            ));
        }
        self.update(|g| g.saved.licencia = Some(frl1.to_owned()));
        Ok(l)
    }

    /// Licencia gratis presente: alta si falta, o renovación si ya había alta pero no licencia.
    async fn ensure_license(&self) -> Result<(), Fail> {
        let (registered, has_license) = {
            let g = self.inner.lock().unwrap();
            (g.saved.registrada, g.saved.licencia.is_some())
        };
        if !registered {
            self.register().await
        } else if !has_license {
            self.renew_license().await
        } else {
            Ok(())
        }
    }

    async fn renew_license(&self) -> Result<(), Fail> {
        self.cloud()?;
        let identity = self.identity()?;
        let linked = self.inner.lock().unwrap().saved.vinculada;
        let bearer = if linked {
            Some(self.access_token().await?)
        } else {
            None
        };
        let _guard = self.net.lock().await;
        let body =
            json!({"install_id": identity.install_id, "integridad": {"build_id": self.build_id}});
        match self
            .post("/v1/licencia/renovar", Some(&body), bearer.as_deref())
            .await
        {
            Ok(reply) => {
                self.adopt_license(reply.body["frl1"].as_str().unwrap_or_default(), &identity)?;
                Ok(())
            }
            Err(CloudError::Problem { code, .. }) if code == "licencia_revocada" => {
                self.fall_back_to_guest();
                Ok(())
            }
            Err(e) => Err(self.describe(&e)),
        }
    }

    /// Vuelve a invitado: borra tokens y licencia (la licencia de cuenta ya no vale).
    fn fall_back_to_guest(&self) {
        self.update(|g| {
            g.saved.vinculada = false;
            g.saved.usuario = None;
            g.saved.token_actualizacion = None;
            g.saved.token_acceso = None;
            g.saved.token_acceso_expira = None;
            g.saved.licencia = None;
            g.link = None;
        });
    }

    /// Token de acceso vigente; si venció lo rota con el token de actualización.
    async fn access_token(&self) -> Result<String, Fail> {
        let now = self.server_now();
        let (access, expires, refresh) = {
            let g = self.inner.lock().unwrap();
            (
                g.saved.token_acceso.clone(),
                g.saved.token_acceso_expira,
                g.saved.token_actualizacion.clone(),
            )
        };
        if let (Some(a), Some(e)) = (access, expires)
            && e > now + 30
        {
            return Ok(a);
        }
        let refresh = refresh.ok_or_else(|| {
            FerimentyError::Unavailable("Tu sesión terminó. Vuelve a vincular tu cuenta.".into())
        })?;
        let _guard = self.net.lock().await;
        let identity = self.identity()?;
        match self
            .post(
                "/v1/app/token/renovar",
                Some(&json!({"token_actualizacion": refresh})),
                None,
            )
            .await
        {
            Ok(reply) => {
                self.apply_token_response(&reply.body, &identity)?;
                Ok(self
                    .inner
                    .lock()
                    .unwrap()
                    .saved
                    .token_acceso
                    .clone()
                    .unwrap_or_default())
            }
            Err(CloudError::Problem { status, .. }) if status == 401 || status == 403 => {
                self.fall_back_to_guest();
                Err(FerimentyError::Unavailable(
                    "Tu sesión terminó. Vuelve a vincular tu cuenta.".into(),
                ))
            }
            Err(e) => Err(self.describe(&e)),
        }
    }

    fn apply_token_response(&self, body: &Value, identity: &Identity) -> Result<(), Fail> {
        let missing =
            || FerimentyError::Unavailable("La respuesta de tu cuenta está incompleta.".into());
        let refresh = body["token_actualizacion"].as_str().ok_or_else(missing)?;
        let access = body["token_acceso"].as_str().ok_or_else(missing)?;
        let expires = body["token_acceso_expira_en"]
            .as_str()
            .and_then(parse_rfc3339)
            .unwrap_or(self.server_now() + 600);
        self.adopt_license(
            body["licencia"]["frl1"].as_str().unwrap_or_default(),
            identity,
        )?;
        let user = body["cuenta"]["usuario"].as_str().map(str::to_owned);
        self.update(|g| {
            g.saved.vinculada = true;
            g.saved.decidido = true;
            g.saved.registrada = true;
            g.saved.token_actualizacion = Some(refresh.to_owned());
            g.saved.token_acceso = Some(access.to_owned());
            g.saved.token_acceso_expira = Some(expires);
            if user.is_some() {
                g.saved.usuario = user;
            }
        });
        Ok(())
    }

    // ---------------------------------------------------------------- vínculo

    /// Un paso del sondeo del código de dispositivo. Público para que las pruebas y el sondeo en segundo plano
    /// compartan el mismo camino.
    pub async fn poll_link_once(&self) -> &'static str {
        let (generation, device_code, expires_at) = {
            let g = self.inner.lock().unwrap();
            match &g.link {
                Some(l) if l.state == LinkState::Pending => {
                    (l.generation, l.device_code.clone(), l.expires_at)
                }
                Some(l) => return l.state.as_str(),
                None => return "error",
            }
        };
        if self.server_now() >= expires_at {
            return self.finish_link(generation, LinkState::Expired);
        }
        let identity = match self.identity() {
            Ok(i) => i,
            Err(_) => return self.finish_link(generation, LinkState::Failed),
        };
        let body = json!({
            "device_code": device_code,
            "install_id": identity.install_id,
            "claves": identity.public_keys(),
        });
        let _guard = self.net.lock().await;
        match self
            .post("/v1/app/dispositivo/token", Some(&body), None)
            .await
        {
            Ok(reply) => match self.apply_token_response(&reply.body, &identity) {
                Ok(()) => self.finish_link(generation, LinkState::Linked),
                Err(_) => self.finish_link(generation, LinkState::Failed),
            },
            Err(CloudError::Problem { code, .. }) => match code.as_str() {
                "authorization_pending" => LinkState::Pending.as_str(),
                "slow_down" => {
                    self.with_link(generation, |l| l.interval += 5);
                    LinkState::Pending.as_str()
                }
                "expired_token" => self.finish_link(generation, LinkState::Expired),
                _ => self.finish_link(generation, LinkState::Failed),
            },
            Err(_) => {
                // Sin red: el código sigue vivo hasta que expire; se insiste unas cuantas veces.
                let gave_up = self
                    .with_link(generation, |l| {
                        l.failures += 1;
                        l.failures >= 12
                    })
                    .unwrap_or(false);
                if gave_up {
                    self.finish_link(generation, LinkState::Failed)
                } else {
                    LinkState::Pending.as_str()
                }
            }
        }
    }

    fn with_link<R>(&self, generation: u64, f: impl FnOnce(&mut Link) -> R) -> Option<R> {
        let mut g = self.inner.lock().unwrap();
        g.link
            .as_mut()
            .filter(|l| l.generation == generation)
            .map(f)
    }

    fn finish_link(&self, generation: u64, state: LinkState) -> &'static str {
        self.with_link(generation, |l| l.state = state);
        state.as_str()
    }

    fn link_json(&self) -> Option<Value> {
        let g = self.inner.lock().unwrap();
        g.link.as_ref().map(|l| {
            json!({
                "estado": l.state.as_str(),
                "codigo": l.code,
                "expira_en": format_rfc3339(l.expires_at),
            })
        })
    }

    fn spawn_poll(self: &Arc<Self>, generation: u64) {
        let me = self.clone();
        tokio::spawn(async move {
            loop {
                let wait = {
                    let g = me.inner.lock().unwrap();
                    match &g.link {
                        Some(l) if l.generation == generation && l.state == LinkState::Pending => {
                            l.interval.max(5) as u64
                        }
                        _ => return,
                    }
                };
                tokio::time::sleep(Duration::from_secs(wait)).await;
                if me.poll_link_once().await != "pendiente" {
                    return;
                }
            }
        });
    }

    /// Empieza el vínculo. Recibe `Arc` porque lanza el sondeo en segundo plano.
    pub async fn start_link_arc(self: &Arc<Self>) -> Result<Value, Fail> {
        self.cloud()?;
        // Un código vivo se reutiliza: el servidor limita los intentos por código.
        let now = self.server_now();
        let reuse = {
            let g = self.inner.lock().unwrap();
            g.link
                .as_ref()
                .filter(|l| l.state == LinkState::Pending && l.expires_at > now)
                .map(|l| (l.code.clone(), l.expires_at))
        };
        let (code, expires_at) = match reuse {
            Some(x) => x,
            None => {
                self.ensure_license_for_link().await?;
                let _guard = self.net.lock().await;
                let reply = self
                    .post("/v1/app/dispositivo/autorizar", None, None)
                    .await
                    .map_err(|e| self.describe(&e))?;
                let b = &reply.body;
                let (Some(device_code), Some(user_code)) =
                    (b["device_code"].as_str(), b["user_code"].as_str())
                else {
                    return Err(FerimentyError::Unavailable(
                        "La respuesta de tu cuenta está incompleta.".into(),
                    ));
                };
                let expires_at = self.server_now() + b["expires_in"].as_i64().unwrap_or(600);
                let generation = {
                    let mut g = self.inner.lock().unwrap();
                    g.generation += 1;
                    let generation = g.generation;
                    g.link = Some(Link {
                        state: LinkState::Pending,
                        code: user_code.to_owned(),
                        expires_at,
                        device_code: device_code.to_owned(),
                        interval: b["interval"].as_i64().unwrap_or(5),
                        generation,
                        failures: 0,
                    });
                    generation
                };
                if self.auto_poll {
                    self.spawn_poll(generation);
                }
                (user_code.to_owned(), expires_at)
            }
        };
        let url = format!("{}/activar/?codigo={code}", self.origin);
        let opened = self.open_allowed(&url).await;
        Ok(json!({
            "codigo": code,
            "url": url,
            "expira_en": format_rfc3339(expires_at),
            "navegador_abierto": opened,
        }))
    }

    async fn ensure_license_for_link(&self) -> Result<(), Fail> {
        self.register().await
    }

    // ---------------------------------------------------------------- web

    /// ¿Es `url` una dirección que la app puede abrir? Solo el origen configurado y tres rutas fijas.
    pub fn is_allowed_web_url(&self, url: &str) -> bool {
        allowed_web_url(&self.origin, url)
    }

    async fn open_allowed(&self, url: &str) -> bool {
        self.is_allowed_web_url(url) && self.opener.open(url).await
    }

    // ---------------------------------------------------------------- JSON de estado

    fn status_json(&self) -> Value {
        let now = self.server_now();
        let g = self.inner.lock().unwrap();
        let linked = g.saved.vinculada;
        let license = g
            .saved
            .licencia
            .as_deref()
            .and_then(|t| verify_license(t, &g.trust, now).ok());
        let ent = quota::entitlement(license.as_ref(), now, g.saved.ultimo_visto, linked);
        let used = quota::used_today(&g.saved.libro, now);
        let (limit, remaining) = match ent.limit {
            Some(l) => (json!(l), json!(l.saturating_sub(used))),
            None => (Value::Null, Value::Null),
        };
        let plan = if ent.enforce && ent.plan == Plan::Premium {
            "premium"
        } else {
            "gratis"
        };
        let state = if linked {
            "vinculada"
        } else if g.saved.decidido {
            "invitado"
        } else {
            "sin_decidir"
        };
        let link = g.link.as_ref().map(|l| {
            json!({
                "estado": l.state.as_str(),
                "codigo": l.code,
                "expira_en": format_rfc3339(l.expires_at),
            })
        });
        let connected = self.enabled && (self.root.is_some() || g.keys_ready) && g.online;
        json!({
            "estado": state,
            "decidido": g.saved.decidido || linked,
            "plan": plan,
            "correo": Value::Null,
            "usuario": g.saved.usuario,
            "cuota": {
                "limite": limit,
                "usados": used,
                "restan": remaining,
                "reinicia_en": format_rfc3339(quota::resets_at(now)),
                "aplicada": ent.enforce,
            },
            "origen": self.origin,
            "conexion": if connected { "ok" } else { "sin_conexion" },
            "vinculo": link,
        })
    }

    // ---------------------------------------------------------------- segundo plano

    /// Una pasada de mantenimiento: claves, alta/licencia y renovación. Nunca falla hacia fuera.
    pub async fn tick(&self) {
        if !self.network_possible() {
            return;
        }
        let _ = self.ensure_keys().await;
        let (decided, has_license) = {
            let g = self.inner.lock().unwrap();
            (
                g.saved.decidido || g.saved.vinculada,
                g.saved.licencia.is_some(),
            )
        };
        if !decided || !(self.consent)() {
            return;
        }
        if !has_license {
            let _ = self.ensure_license().await;
            return;
        }
        if self.needs_renewal() {
            let _ = self.renew_license().await;
        }
    }

    fn needs_renewal(&self) -> bool {
        let now = self.server_now();
        let Some(token) = self.inner.lock().unwrap().saved.licencia.clone() else {
            return false;
        };
        let trust = self.trust();
        match verify_license(&token, &trust, now) {
            Ok(l) => now >= l.iat + (l.exp - l.iat) / 2,
            // Una licencia que ya no se verifica (p. ej. clave rotada) se pide de nuevo.
            Err(_) => true,
        }
    }

    /// Lanza el mantenimiento periódico (al arrancar y cada 15 minutos).
    pub fn spawn_background(self: &Arc<Self>) {
        if !self.network_possible() {
            return;
        }
        let me = self.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(2)).await;
            loop {
                me.tick().await;
                tokio::time::sleep(Duration::from_secs(15 * 60)).await;
            }
        });
    }

    /// Transacción del cupo 3D sobre el estado en disco. `change` recibe las reservas, si hay premium y el
    /// instante de cuota, que nunca retrocede respecto a lo ya visto (un reloj atrasado no regala videos).
    fn with_3d<R>(
        &self,
        change: impl FnOnce(&mut std::collections::BTreeMap<String, Video3d>, bool, i64) -> R,
    ) -> std::io::Result<R> {
        let now = self.server_now();
        // La identidad liga la licencia a esta instalación: una copiada de otro equipo no cuenta.
        let device = self.identity().ok().map(|i| device_id(&i.verifying()));
        let mut g = self.inner.lock().unwrap();
        let trust = g.trust.clone();
        let (result, videos, seen) = self.store.transaction(&g.saved, |saved| {
            let license = saved
                .licencia
                .as_deref()
                .and_then(|t| verify_license(t, &trust, now).ok())
                .filter(|l| Some(&l.cnf) == device.as_ref());
            let premium = quota::premium_now(license.as_ref(), now, saved.ultimo_visto);
            let at = now.max(saved.ultimo_visto.unwrap_or(now));
            saved.ultimo_visto = Some(at);
            let result = change(&mut saved.tres_d, premium, at);
            (result, saved.tres_d.clone(), saved.ultimo_visto)
        })?;
        g.saved.tres_d = videos;
        g.saved.ultimo_visto = g.saved.ultimo_visto.max(seen);
        Ok(result)
    }

    fn quota_3d_message(&self, retry_at: i64) -> String {
        let hours = ((retry_at - self.server_now()).max(0) + 3599) / 3600;
        format!(
            "Hoy ya hiciste tu video 3D gratis. El cupo se renueva a medianoche UTC ({}), en unas {hours} h. \
             Opciones: esperar; pasar a premium para hacer 3D sin tope ({}/planes/); o ensamblar este video en 2D \
             de forma explícita (pide a tu IA assemble_video con use_3d=false; las escenas 3D se conservan).",
            format_rfc3339(retry_at),
            self.origin
        )
    }

    fn quota_message(&self, ent: &quota::Entitlement, retry_at: i64) -> String {
        let hours = ((retry_at - self.server_now()).max(0) + 3599) / 3600;
        let hora = format_rfc3339(retry_at);
        let plans = format!("{}/planes/", self.origin);
        let used_up = if ent.limit == Some(1) {
            "Hoy ya usaste tu video gratis (sin cuenta tienes 1 al día). Vincula tu cuenta gratis para tener 4 al día".to_owned()
        } else {
            format!(
                "Hoy ya usaste tus {} videos gratis. Para videos sin tope mira los planes",
                ent.limit.unwrap_or(0)
            )
        };
        format!(
            "{used_up} o mira los planes: {plans}. La cuota se renueva a medianoche UTC ({hora}), en unas {hours} h."
        )
    }
}

fn allowed_web_url(origin: &str, url: &str) -> bool {
    let Some(rest) = url.strip_prefix(origin) else {
        return false;
    };
    if url.bytes().any(|b| b <= b' ' || b == b'\\' || b == b'#') {
        return false;
    }
    match rest {
        "/cuenta/" | "/planes/" => true,
        _ => rest.strip_prefix("/activar/?codigo=").is_some_and(|c| {
            (1..=16).contains(&c.len()) && c.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        }),
    }
}

async fn solve_pow(challenge: String, bits: u32) -> String {
    tokio::task::spawn_blocking(move || {
        let mut n: u64 = 0;
        loop {
            let digest = Sha256::digest(format!("{challenge}:{n}").as_bytes());
            let mut left = bits;
            let mut ok = true;
            for b in digest.iter() {
                if left == 0 {
                    break;
                }
                let z = b.leading_zeros();
                if left >= 8 {
                    if z < 8 {
                        ok = false;
                        break;
                    }
                    left -= 8;
                } else {
                    ok = z >= left;
                    break;
                }
            }
            if ok {
                return n.to_string();
            }
            n += 1;
        }
    })
    .await
    .unwrap_or_default()
}

// -------------------------------------------------------------------- puertos

/// Envoltorio que implementa los puertos sobre `Arc<AccountService>` (el vínculo necesita el `Arc`).
#[derive(Clone)]
pub struct AccountHandle(pub Arc<AccountService>);

#[async_trait]
impl Account for AccountHandle {
    async fn status(&self) -> Value {
        self.0.status_json()
    }

    fn decided(&self) -> bool {
        let g = self.0.inner.lock().unwrap();
        g.saved.decidido || g.saved.vinculada
    }

    async fn start_link(&self) -> Result<Value, FerimentyError> {
        self.0.start_link_arc().await
    }

    async fn link_status(&self) -> Result<Value, FerimentyError> {
        // Un código vencido se marca aunque el sondeo aún no haya pasado.
        {
            let now = self.0.server_now();
            let mut g = self.0.inner.lock().unwrap();
            if let Some(l) = g.link.as_mut()
                && l.state == LinkState::Pending
                && l.expires_at <= now
            {
                l.state = LinkState::Expired;
            }
        }
        if let Some(v) = self.0.link_json() {
            return Ok(v);
        }
        if self.0.inner.lock().unwrap().saved.vinculada {
            return Ok(json!({"estado": "vinculada", "codigo": "", "expira_en": ""}));
        }
        Err(FerimentyError::NotFound("vínculo en curso".into()))
    }

    async fn continue_without_account(&self) -> Result<Value, FerimentyError> {
        self.0.update(|g| g.saved.decidido = true);
        // Mejor esfuerzo: sin conexión (o sin aceptar aún los documentos) queda pendiente, sin error.
        if self.0.network_possible() && (self.0.consent)() {
            let _ = self.0.ensure_license().await;
        }
        Ok(self.0.status_json())
    }

    async fn sign_out(&self) -> Result<Value, FerimentyError> {
        let linked = self.0.inner.lock().unwrap().saved.vinculada;
        if linked && self.0.network_possible() {
            // Mejor esfuerzo: el servidor revoca el vínculo; si no hay red, igual se cierra aquí.
            if let Ok(token) = self.0.access_token().await {
                let _guard = self.0.net.lock().await;
                let _ = self
                    .0
                    .post("/v1/app/cerrar-sesion", None, Some(&token))
                    .await;
            }
        }
        self.0.fall_back_to_guest();
        self.0.update(|g| g.saved.decidido = true);
        if self.0.network_possible() && (self.0.consent)() {
            let _ = self.0.ensure_license().await;
        }
        Ok(self.0.status_json())
    }

    async fn open_web(&self, dest: &str) -> Result<Value, FerimentyError> {
        let path = match dest {
            "cuenta" => "/cuenta/",
            "planes" => "/planes/",
            _ => {
                return Err(bad_request(
                    "/destino",
                    "El destino debe ser «cuenta» o «planes».",
                    "Usa destino = cuenta o planes.",
                ));
            }
        };
        let url = format!("{}{path}", self.0.origin);
        let opened = self.0.open_allowed(&url).await;
        Ok(json!({"url": url, "navegador_abierto": opened}))
    }
}

#[async_trait]
impl VideoQuota for AccountHandle {
    async fn reserve_video(&self, project: &ProjectId) -> Result<(), FerimentyError> {
        let now = self.0.server_now();
        let verdict = {
            let mut g = self.0.inner.lock().unwrap();
            let linked = g.saved.vinculada;
            let license = g
                .saved
                .licencia
                .as_deref()
                .and_then(|t| verify_license(t, &g.trust, now).ok());
            let ent = quota::entitlement(license.as_ref(), now, g.saved.ultimo_visto, linked);
            g.saved.ultimo_visto = Some(g.saved.ultimo_visto.unwrap_or(0).max(now));
            let r = quota::reserve_video(&mut g.saved.libro, &ent, &project.to_string(), now);
            let snapshot = g.saved.clone();
            drop(g);
            self.0.persist(&snapshot);
            r.map_err(|d| (ent, d.retry_at))
        };
        verdict.map_err(|(ent, retry_at)| {
            FerimentyError::QuotaExceeded(self.0.quota_message(&ent, retry_at))
        })
    }

    async fn quota_status(&self) -> Value {
        self.0.status_json()["cuota"].clone()
    }

    async fn quota_3d(&self, project: Option<&ProjectId>) -> Quota3d {
        let key = project.map(ToString::to_string).unwrap_or_default();
        self.0
            .with_3d(|videos, premium, now| {
                let used = quota::used_3d(videos, now);
                Quota3d {
                    allowed: premium
                        || used < quota::FREE_3D_PER_DAY
                        || quota::holds_3d(videos, premium, &key, now),
                    used,
                    limit: (!premium).then_some(quota::FREE_3D_PER_DAY),
                    resets_at: format_rfc3339(quota::resets_at(now)),
                }
            })
            .unwrap_or_default()
    }

    async fn reserve_3d(&self, project: &ProjectId) -> Result<(), FerimentyError> {
        let key = project.to_string();
        self.0
            .with_3d(|videos, premium, now| quota::reserve_3d(videos, premium, &key, now))
            .map_err(|e| FerimentyError::Internal(format!("cuota 3D: {e}")))?
            .map_err(|d| FerimentyError::QuotaExceeded(self.0.quota_3d_message(d.retry_at)))
    }

    async fn finish_3d(&self, project: &ProjectId, produced: bool) {
        let key = project.to_string();
        if let Err(e) = self
            .0
            .with_3d(|videos, _, now| quota::finish_3d(videos, &key, now, produced))
        {
            eprintln!("cuenta: no pude cerrar la cuota 3D: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_configured_origin_and_three_fixed_paths_are_openable() {
        let o = "https://ferimenty.com";
        for ok in [
            "https://ferimenty.com/cuenta/",
            "https://ferimenty.com/planes/",
            "https://ferimenty.com/activar/?codigo=ABCD-EFGH",
        ] {
            assert!(allowed_web_url(o, ok), "{ok}");
        }
        for bad in [
            "https://ferimenty.com.evil.test/cuenta/",
            "https://evil.test/cuenta/",
            "http://ferimenty.com/cuenta/",
            "https://ferimenty.com/otra/",
            "https://ferimenty.com/cuenta/../x",
            "https://ferimenty.com/activar/?codigo=A&x=1",
            "https://ferimenty.com/activar/?codigo=",
            "https://ferimenty.com/cuenta/ ",
            "https://ferimenty.com/cuenta/#x",
            "file:///etc/passwd",
            "-a Calculator",
            "https://ferimenty.com@evil.test/cuenta/",
        ] {
            assert!(!allowed_web_url(o, bad), "{bad}");
        }
    }

    #[test]
    fn settings_resolve_origin_switch_and_keys() {
        let none = |_: &str| None;
        let cfg = ferimenty_config::CloudConfig::default();
        let s = AccountSettings::from_config(&cfg, &none).unwrap();
        assert_eq!(s.origin, DEFAULT_ORIGIN);
        assert!(s.enabled && s.root.is_none() && !s.keys_ready);

        let env = |k: &str| match k {
            "FERIMENTY_CLOUD_ORIGIN" => Some("http://127.0.0.1:9999/".to_owned()),
            "FERIMENTY_CLOUD" => Some("off".to_owned()),
            _ => None,
        };
        let s = AccountSettings::from_config(&cfg, &env).unwrap();
        assert_eq!(s.origin, "http://127.0.0.1:9999");
        assert!(!s.enabled);

        let bad_origin =
            |k: &str| (k == "FERIMENTY_CLOUD_ORIGIN").then(|| "http://ferimenty.com".to_owned());
        assert!(AccountSettings::from_config(&cfg, &bad_origin).is_err());
        let bad_key = |k: &str| (k == "FERIMENTY_CLOUD_ROOT_KEY").then(|| "00".to_owned());
        assert!(AccountSettings::from_config(&cfg, &bad_key).is_err());
    }

    #[tokio::test]
    async fn proof_of_work_meets_the_requested_bits() {
        let sol = solve_pow("abc:2026-11-20".into(), 12).await;
        let d = Sha256::digest(format!("abc:2026-11-20:{sol}").as_bytes());
        assert_eq!(d[0], 0);
        assert!(d[1] >> 4 == 0);
    }
}
