//! Puerto de persistencia: un almacen de documentos minimo con transacciones.
//!
//! Disenado para que el MISMO codigo de dominio corra contra memoria (testkit) y contra MongoDB:
//! - documentos JSON con `_id` (texto) y `v` (version, la gestiona el almacen);
//! - unicidad solo por `_id`: las claves unicas secundarias (correo, usuario, huella de clave...) se
//!   reservan como documentos `uniq/<clave>` dentro de la misma transaccion;
//! - `transact` es todo-o-nada (en Mongo, transaccion multi-documento: replica set obligatorio);
//! - `incr` es un contador atomico con caducidad (limites de tasa, `senales_tmp`).
//!
//! Los TTL usan el campo numerico `purgar_en` (segundos Unix); el adaptador de Mongo lo convierte a
//! fecha BSON para el indice TTL del contrato.

use async_trait::async_trait;
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

pub type Doc = Value;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StoreError {
    #[error("documento duplicado: {0}/{1}")]
    Duplicate(String, String),
    #[error("conflicto de version o precondicion: {0}/{1}")]
    Conflict(String, String),
    #[error("almacen: {0}")]
    Backend(String),
}

impl StoreError {
    pub fn is_duplicate(&self) -> bool {
        matches!(self, StoreError::Duplicate(..))
    }
    pub fn is_conflict(&self) -> bool {
        matches!(self, StoreError::Conflict(..))
    }
}

/// Precondicion sobre un documento.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Expect {
    /// Sin precondicion (upsert).
    Any,
    /// El documento no debe existir.
    Absent,
    /// El documento debe existir con esa `v`.
    Version(u64),
}

#[derive(Debug, Clone)]
pub enum Op {
    /// Falla con `Duplicate` si existe.
    Insert {
        coll: &'static str,
        id: String,
        doc: Doc,
    },
    /// Reemplaza (o crea, segun `expect`); la `v` resultante es `anterior + 1`.
    Put {
        coll: &'static str,
        id: String,
        doc: Doc,
        expect: Expect,
    },
    Delete {
        coll: &'static str,
        id: String,
        expect: Expect,
    },
    /// Solo comprueba la precondicion.
    Assert {
        coll: &'static str,
        id: String,
        expect: Expect,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cmp {
    Eq,
    Ne,
    Lt,
    Lte,
    Gt,
    Gte,
}

#[derive(Debug, Clone)]
pub struct Cond {
    pub field: &'static str,
    pub cmp: Cmp,
    pub value: Value,
}

impl Cond {
    pub fn eq(field: &'static str, v: impl Into<Value>) -> Self {
        Self {
            field,
            cmp: Cmp::Eq,
            value: v.into(),
        }
    }
    pub fn lt(field: &'static str, v: impl Into<Value>) -> Self {
        Self {
            field,
            cmp: Cmp::Lt,
            value: v.into(),
        }
    }
    pub fn lte(field: &'static str, v: impl Into<Value>) -> Self {
        Self {
            field,
            cmp: Cmp::Lte,
            value: v.into(),
        }
    }
    pub fn gt(field: &'static str, v: impl Into<Value>) -> Self {
        Self {
            field,
            cmp: Cmp::Gt,
            value: v.into(),
        }
    }
    pub fn ne(field: &'static str, v: impl Into<Value>) -> Self {
        Self {
            field,
            cmp: Cmp::Ne,
            value: v.into(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Sort {
    pub field: &'static str,
    pub desc: bool,
}

#[async_trait]
pub trait DocStore: Send + Sync {
    async fn get(&self, coll: &str, id: &str) -> Result<Option<Doc>, StoreError>;
    async fn find(
        &self,
        coll: &str,
        filter: &[Cond],
        sort: Option<Sort>,
        limit: usize,
    ) -> Result<Vec<Doc>, StoreError>;
    /// Aplica todas las operaciones o ninguna.
    async fn transact(&self, ops: Vec<Op>) -> Result<(), StoreError>;
    /// Contador atomico en `coll/id.n`; lo crea con `purgar_en` si no existe. Devuelve el valor nuevo.
    async fn incr(
        &self,
        coll: &'static str,
        id: &str,
        by: i64,
        purgar_en: i64,
    ) -> Result<i64, StoreError>;
    /// `true` si el almacen puede ejecutar transacciones (se exige para emitir tickets).
    async fn ready(&self) -> Result<bool, StoreError>;
}

/// Documento tipado: `_id` y `v` los gestiona el almacen.
pub trait Record: Serialize + DeserializeOwned + Sized {
    const COLL: &'static str;
    fn id(&self) -> String;
    fn ver(&self) -> u64;
}

pub fn to_doc<R: Record>(r: &R) -> Doc {
    let mut v = serde_json::to_value(r).expect("registro serializable");
    if let Some(o) = v.as_object_mut() {
        o.insert("_id".into(), Value::String(r.id()));
    }
    v
}

pub fn from_doc<R: Record>(d: Doc) -> Result<R, StoreError> {
    serde_json::from_value(d)
        .map_err(|e| StoreError::Backend(format!("documento ilegible en {}: {e}", R::COLL)))
}

pub fn ins<R: Record>(r: &R) -> Op {
    Op::Insert {
        coll: R::COLL,
        id: r.id(),
        doc: to_doc(r),
    }
}
/// Reemplazo con control de version optimista (`r.v` leida del almacen).
pub fn put<R: Record>(r: &R) -> Op {
    Op::Put {
        coll: R::COLL,
        id: r.id(),
        doc: to_doc(r),
        expect: Expect::Version(r.ver()),
    }
}
pub fn upsert<R: Record>(r: &R) -> Op {
    Op::Put {
        coll: R::COLL,
        id: r.id(),
        doc: to_doc(r),
        expect: Expect::Any,
    }
}
pub fn del<R: Record>(id: &str) -> Op {
    Op::Delete {
        coll: R::COLL,
        id: id.to_string(),
        expect: Expect::Any,
    }
}
/// Borra un documento por coleccion e id.
pub fn del_key(coll: &'static str, id: &str) -> Op {
    Op::Delete {
        coll,
        id: id.to_string(),
        expect: Expect::Any,
    }
}
pub fn absent(coll: &'static str, id: &str) -> Op {
    Op::Assert {
        coll,
        id: id.to_string(),
        expect: Expect::Absent,
    }
}
/// Reserva de una clave unica secundaria (coleccion `uniq`) que apunta a `target` (id del dueno).
pub fn reserve(key: &str, target: &str) -> Op {
    Op::Insert {
        coll: "uniq",
        id: key.to_string(),
        doc: serde_json::json!({"_id": key, "ref": target}),
    }
}
/// Igual que [`reserve`] pero caduca (`purgar_en`).
pub fn reserve_until(key: &str, target: &str, purgar_en: i64) -> Op {
    Op::Insert {
        coll: "uniq",
        id: key.to_string(),
        doc: serde_json::json!({"_id": key, "ref": target, "purgar_en": purgar_en}),
    }
}
/// Cambia el destino de una reserva existente (re-vinculacion).
pub fn retarget(key: &str, target: &str) -> Op {
    Op::Put {
        coll: "uniq",
        id: key.to_string(),
        doc: serde_json::json!({"_id": key, "ref": target}),
        expect: Expect::Any,
    }
}
/// Destino de una reserva, si existe.
pub async fn lookup(s: &dyn DocStore, key: &str) -> Result<Option<String>, StoreError> {
    Ok(s.get("uniq", key)
        .await?
        .and_then(|d| d.get("ref").and_then(Value::as_str).map(String::from)))
}
pub fn release(key: &str) -> Op {
    Op::Delete {
        coll: "uniq",
        id: key.to_string(),
        expect: Expect::Any,
    }
}

pub async fn load<R: Record>(s: &dyn DocStore, id: &str) -> Result<Option<R>, StoreError> {
    s.get(R::COLL, id).await?.map(from_doc).transpose()
}

pub async fn find<R: Record>(
    s: &dyn DocStore,
    filter: &[Cond],
    sort: Option<Sort>,
    limit: usize,
) -> Result<Vec<R>, StoreError> {
    s.find(R::COLL, filter, sort, limit)
        .await?
        .into_iter()
        .map(from_doc)
        .collect()
}

pub async fn find_one<R: Record>(
    s: &dyn DocStore,
    filter: &[Cond],
) -> Result<Option<R>, StoreError> {
    Ok(find::<R>(s, filter, None, 1).await?.pop())
}

/// Indices que el adaptador de Mongo crea al arrancar (ademas del TTL sobre `purgar_en` de cada
/// coleccion). Correspondencia con `docs/contratos/cloud-mongo-schemas/indexes.md` en CLOUD-FASE1.md.
pub const COLLECTIONS: &[&str] = &[
    "cuentas",
    "credenciales",
    "sesiones_web",
    "desafios_login",
    "tokens_unicos",
    "instalaciones",
    "dispositivos",
    "aceptaciones",
    "uniq",
    "autorizaciones_app", // Solo TTL de solicitudes PKCE anteriores.
    "codigos_dispositivo",
    "vinculos_app",
    "licencias",
    "revocaciones",
    "meta",
    "tickets",
    "ledger_uso",
    "ops",
    "suscripciones",
    "promos_social",
    "periodos_social",
    "intentos_pago",
    "derechos",
    "eventos_webhook",
    "lista_registro",
    "senales_tmp",
    "auditoria",
];

/// (coleccion, campos del indice no unico). El unico real es `_id`.
pub const SECONDARY_INDEXES: &[(&str, &[&str])] = &[
    ("cuentas", &["id"]),
    ("cuentas", &["correo"]),
    ("cuentas", &["usuario"]),
    ("periodos_social", &["cuenta_id"]),
    ("suscripciones", &["cuenta_id"]),
    ("vinculos_app", &["cuenta_id", "estado"]),
    ("tickets", &["sujeto_id", "estado"]),
    ("tickets", &["estado", "exp_activacion"]),
    ("tickets", &["estado", "cierre_hasta"]),
    ("ledger_uso", &["sujeto_tipo", "sujeto_id", "idx"]),
    ("revocaciones", &["rev_epoch"]),
    ("aceptaciones", &["sujeto_tipo", "sujeto_id", "seq"]),
    ("sesiones_web", &["cuenta_id", "revocada", "sid_hash"]),
    ("instalaciones", &["cuenta_id"]),
    ("lista_registro", &["estado"]),
    ("vinculos_app", &["access_hash"]),
    ("vinculos_app", &["refresh_hash"]),
    ("vinculos_app", &["refresh_prev"]),
    ("autorizaciones_app", &["code_hash"]),
    ("codigos_dispositivo", &["user_code_hash"]),
    ("codigos_dispositivo", &["cuenta_id", "estado"]),
    ("licencias", &["dispositivo_id", "plan", "estado"]),
    ("eventos_webhook", &["proveedor", "evento_id"]),
    // Barrido de `process_pending` (estado + vencimiento del backoff o del lease).
    ("eventos_webhook", &["estado", "siguiente_intento_en"]),
    ("intentos_pago", &["cuenta_id", "estado"]),
    ("promos_social", &["cuenta_id"]),
    ("promos_social", &["estado", "solicitado_en"]),
    ("promos_social", &["correo_pendiente_en"]),
];
