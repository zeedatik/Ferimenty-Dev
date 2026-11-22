//! Errores uniformes de la API (CLOUD-C1 §3.4): `application/problem+json` con `code` estable.

use thiserror::Error;

/// Codigos estables de la API. El `detail` es fijo por codigo (nunca incluye datos del solicitante).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Code {
    Validacion,
    NoAutenticado,
    FirmaInvalida,
    PosesionInvalida,
    Replay,
    OperacionDistinta,
    ClaveDiscordante,
    InstalacionEliminada,
    LimiteAltas,
    LimiteTasa,
    AceptacionesFaltantes,
    CuotaDiariaAgotada,
    EsfuerzoNoPermitido,
    CreditosAgotados,
    TicketYaActivado,
    TicketExpirado,
    TicketEstadoInvalido,
    LicenciaRevocada,
    DispositivosMaximos,
    IntentoEnCurso,
    SuscripcionActiva,
    DisputaAbierta,
    CupoLleno,
    CodigoInvalido,
    FaseWNoHabilitada,
    Mantenimiento,
    VersionObsoleta,
    NoEncontrado,
    Prohibido,
    NoImplementado,
    Gone,
    AuthorizationPending,
    SlowDown,
    ExpiredToken,
    AccessDenied,
    YaVinculada,
    ReusoDetectado,
}

impl Code {
    pub const fn as_str(self) -> &'static str {
        match self {
            Code::Validacion => "validacion",
            Code::NoAutenticado => "no_autenticado",
            Code::FirmaInvalida => "firma_invalida",
            Code::PosesionInvalida => "posesion_invalida",
            Code::Replay => "replay",
            Code::OperacionDistinta => "operacion_distinta",
            Code::ClaveDiscordante => "clave_discordante",
            Code::InstalacionEliminada => "instalacion_eliminada",
            Code::LimiteAltas => "limite_altas",
            Code::LimiteTasa => "limite_tasa",
            Code::AceptacionesFaltantes => "aceptaciones_faltantes",
            Code::CuotaDiariaAgotada => "cuota_diaria_agotada",
            Code::EsfuerzoNoPermitido => "esfuerzo_no_permitido",
            Code::CreditosAgotados => "creditos_agotados",
            Code::TicketYaActivado => "ticket_ya_activado",
            Code::TicketExpirado => "ticket_expirado",
            Code::TicketEstadoInvalido => "ticket_estado_invalido",
            Code::LicenciaRevocada => "licencia_revocada",
            Code::DispositivosMaximos => "dispositivos_maximos",
            Code::IntentoEnCurso => "intento_en_curso",
            Code::SuscripcionActiva => "suscripcion_activa",
            Code::DisputaAbierta => "disputa_abierta",
            Code::CupoLleno => "cupo_lleno",
            Code::CodigoInvalido => "codigo_invalido",
            Code::FaseWNoHabilitada => "fase_w_no_habilitada",
            Code::Mantenimiento => "mantenimiento",
            Code::VersionObsoleta => "version_obsoleta",
            Code::NoEncontrado => "no_encontrado",
            Code::Prohibido => "prohibido",
            Code::NoImplementado => "no_implementado",
            Code::Gone => "caducado",
            Code::AuthorizationPending => "authorization_pending",
            Code::SlowDown => "slow_down",
            Code::ExpiredToken => "expired_token",
            Code::AccessDenied => "access_denied",
            Code::YaVinculada => "ya_vinculada",
            Code::ReusoDetectado => "reuso_detectado",
        }
    }

    pub const fn status(self) -> u16 {
        match self {
            Code::Validacion
            | Code::CodigoInvalido
            | Code::AuthorizationPending
            | Code::SlowDown
            | Code::ExpiredToken => 400,
            Code::NoAutenticado | Code::FirmaInvalida | Code::PosesionInvalida => 401,
            Code::CuotaDiariaAgotada
            | Code::EsfuerzoNoPermitido
            | Code::CreditosAgotados
            | Code::LicenciaRevocada
            | Code::Prohibido
            | Code::AccessDenied
            | Code::ReusoDetectado => 403,
            Code::NoEncontrado | Code::FaseWNoHabilitada => 404,
            Code::Replay
            | Code::OperacionDistinta
            | Code::ClaveDiscordante
            | Code::TicketYaActivado
            | Code::TicketEstadoInvalido
            | Code::DispositivosMaximos
            | Code::IntentoEnCurso
            | Code::SuscripcionActiva
            | Code::DisputaAbierta
            | Code::CupoLleno
            | Code::YaVinculada => 409,
            Code::InstalacionEliminada | Code::TicketExpirado | Code::Gone => 410,
            Code::AceptacionesFaltantes => 422,
            Code::VersionObsoleta => 426,
            Code::LimiteAltas | Code::LimiteTasa => 429,
            Code::NoImplementado => 501,
            Code::Mantenimiento => 503,
        }
    }

    /// Titulo corto y detalle fijo (sin datos del solicitante).
    pub const fn texts(self) -> (&'static str, &'static str) {
        match self {
            Code::Validacion => ("Solicitud invalida", "La solicitud no cumple el esquema."),
            Code::NoAutenticado => (
                "No autenticado",
                "Se requiere una sesion o credencial valida.",
            ),
            Code::FirmaInvalida => (
                "Firma invalida",
                "Falta la firma del dispositivo o es invalida.",
            ),
            Code::PosesionInvalida => (
                "Posesion invalida",
                "La prueba de posesion no corresponde a esta peticion.",
            ),
            Code::Replay => ("Repeticion", "La operacion ya se uso con otro contenido."),
            Code::OperacionDistinta => (
                "Operacion distinta",
                "La misma operacion se envio con un cuerpo distinto.",
            ),
            Code::ClaveDiscordante => {
                ("Clave discordante", "La instalacion existe con otra clave.")
            }
            Code::InstalacionEliminada => ("Instalacion eliminada", "La identidad no se reactiva."),
            Code::LimiteAltas => ("Limite de altas", "Se alcanzo el limite diario de altas."),
            Code::LimiteTasa => ("Demasiadas peticiones", "Intenta de nuevo mas tarde."),
            Code::AceptacionesFaltantes => (
                "Aceptaciones faltantes",
                "Faltan documentos vigentes o su version no coincide.",
            ),
            Code::CuotaDiariaAgotada => (
                "Cuota diaria agotada",
                "Se agotaron los videos del dia UTC.",
            ),
            Code::EsfuerzoNoPermitido => {
                ("Esfuerzo no permitido", "Tu plan no admite ese esfuerzo.")
            }
            Code::CreditosAgotados => (
                "Creditos agotados",
                "Se agotaron los creditos de la ventana.",
            ),
            Code::TicketYaActivado => (
                "Ticket ya activado",
                "El ticket se activo con otra operacion.",
            ),
            Code::TicketExpirado => ("Ticket expirado", "El ticket vencio."),
            Code::TicketEstadoInvalido => (
                "Estado invalido",
                "El ticket no esta en un estado que admita esto.",
            ),
            Code::LicenciaRevocada => ("Licencia revocada", "Retira la autorizacion local."),
            Code::DispositivosMaximos => (
                "Dispositivos maximos",
                "La cuenta ya tiene tres dispositivos.",
            ),
            Code::IntentoEnCurso => ("Intento en curso", "Ya hay un intento de pago pendiente."),
            Code::SuscripcionActiva => (
                "Suscripcion activa",
                "Gestiona la suscripcion desde el portal.",
            ),
            Code::DisputaAbierta => ("Disputa abierta", "El cargo tiene una disputa abierta."),
            Code::CupoLleno => ("Cupo lleno", "La lista alcanzo su cupo."),
            Code::CodigoInvalido => (
                "Codigo invalido",
                "Codigo, verificador o instalacion incorrectos.",
            ),
            Code::FaseWNoHabilitada => (
                "Fase W no habilitada",
                "Esta funcion aun no esta disponible.",
            ),
            Code::Mantenimiento => ("En mantenimiento", "Servicio no disponible por ahora."),
            Code::VersionObsoleta => ("Version obsoleta", "Actualiza la aplicacion."),
            Code::NoEncontrado => ("No encontrado", "El recurso no existe."),
            Code::Prohibido => ("Prohibido", "No tienes permiso para esta accion."),
            Code::NoImplementado => (
                "No implementado",
                "Operacion prevista para una fase posterior.",
            ),
            Code::Gone => ("Caducado", "El recurso caduco."),
            Code::AuthorizationPending => {
                ("Autorizacion pendiente", "Aun no se aprueba el codigo.")
            }
            Code::SlowDown => ("Mas despacio", "Consulta con menor frecuencia."),
            Code::ExpiredToken => ("Codigo vencido", "El codigo vencio."),
            Code::AccessDenied => ("Acceso denegado", "El usuario rechazo la solicitud."),
            Code::YaVinculada => (
                "Ya vinculada",
                "La instalacion ya esta vinculada a una cuenta.",
            ),
            Code::ReusoDetectado => ("Reuso detectado", "Se revoco la familia de tokens."),
        }
    }
}

/// Error de la API: codigo estable, estado HTTP y, para 429, `Retry-After`.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("{}", code.as_str())]
pub struct ApiError {
    pub code: Code,
    pub status: u16,
    pub retry_after_s: Option<u64>,
    /// Valor para `instance` (p. ej. el intento existente en `intento_en_curso`).
    pub instance: Option<String>,
}

impl ApiError {
    pub fn new(code: Code) -> Self {
        Self {
            code,
            status: code.status(),
            retry_after_s: None,
            instance: None,
        }
    }
    pub fn with_status(mut self, status: u16) -> Self {
        self.status = status;
        self
    }
    pub fn retry_after(mut self, secs: u64) -> Self {
        self.retry_after_s = Some(secs.max(1));
        self
    }
    pub fn instance(mut self, i: impl Into<String>) -> Self {
        self.instance = Some(i.into());
        self
    }
    pub fn rate_limited(retry_after_s: u64) -> Self {
        Self::new(Code::LimiteTasa).retry_after(retry_after_s)
    }
    /// Fallo de infraestructura: nunca se filtra el detalle.
    pub fn unavailable() -> Self {
        Self::new(Code::Mantenimiento)
    }
    pub fn validation() -> Self {
        Self::new(Code::Validacion)
    }
}

impl From<crate::store::StoreError> for ApiError {
    fn from(_: crate::store::StoreError) -> Self {
        // El detalle del almacen no se expone; se registra en el adaptador.
        ApiError::unavailable()
    }
}
