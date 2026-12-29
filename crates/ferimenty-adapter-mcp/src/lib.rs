//! Servidor MCP local para los casos de uso de Ferimenty.

mod audit;
mod metrics;
mod photo;
mod resources;
mod schema;
mod tools;
mod transport;

pub use photo::{LocalDiffusion, diffusion_home, local_diffusion_ready};
pub use transport::{http_router, serve_stdio};

use ferimenty_domain::{FerimentyError, ValidationIssue};
use ferimenty_ports::{
    ArtifactStore, CatalogService, CreateProject, IllustrationService, PipelineService,
    ProjectService, SceneEditService,
};
use rmcp::model::*;
use rmcp::service::{RequestContext, RoleServer};
use rmcp::{ErrorData, ServerHandler};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::Mutex;

type CreateRequests = Arc<Mutex<BTreeMap<String, (CreateProject, Value)>>>;
type Context = RequestContext<RoleServer>;

const CACHE_PLAYBOOK_MS: u64 = 86_400_000;
const CACHE_PROJECT_MS: u64 = 0;

/// Instrucciones del servidor. OpenClaw entrega solo los primeros 2000 caracteres: ahí va lo que no puede faltar.
const INSTRUCTIONS: &str = concat!(
    "Si la persona te pide un video, aunque solo diga la idea, llama primero a get_video_options: devuelve una propuesta completa y lo que hay disponible en este equipo. ",
    "OBLIGATORIO antes de crear nada: hazle TODAS las preguntas aplicables de get_video_options.questions (tema, duración, formato, voz, estilo, escenas, subtítulos, quién hace el video y, si aparece, ¿animación en 2D o en 3D?), juntas en un mensaje numerado con tu recomendación; no las decidas por ella. Ponlas en tu RESPUESTA FINAL, no en un mensaje intermedio, y termina el turno sin sleep. ",
    "Con modo optimizado o detallado, di qué IA eres y pide su visto bueno para que tu proveedor procese el texto. ",
    "Luego create_project (decisions=confirmed_by_user con asked, o delegated_by_user si te dijo que decidas) y sigue el prompt make_story_video; el resto de reglas está ahí, en ferimenty://playbook/index y al final de estas instrucciones. ",
    "Si el tema es real (personas, obras, marcas, lugares, hechos), BÚSCALO EN LA WEB antes del guion y entrega research con fuentes en submit_story_memory; nada de sombras ni siluetas. ",
    "PLANEA antes de dibujar (solo 2D): plan_scene_visuals y, con animated_html, plan_scene_motion. ",
    "3D: lo anima tu IA de pago, gratis 1 video 3D al día y premium sin tope; si animation=3d, lee ferimenty://playbook/3d y entrega las escenas 3D antes de ensamblar. Lote: submit_scene_3d scenes, preview_scene_3d scene_ids, approve_scenes_3d; sin respaldo 2D. ",
    "Detalle de las preguntas. OBLIGATORIO antes de crear nada: hazle a la persona TODAS las preguntas aplicables de get_video_options.questions (tema, duración, formato, voz, estilo, escenas, subtítulos, quién hace el video: solo tu IA de pago, ambas para ahorrar o solo la IA local, y, si aparece en questions, ¿animación en 2D o en 3D?), juntas en un solo mensaje numerado y con tu recomendación en cada una; no las decidas por ella ni las des por contestadas porque tú propongas un valor. Lo que la persona ya dijo no se vuelve a preguntar: dalo por respondido y confírmalo en la misma lista. Escribe esa lista en tu RESPUESTA FINAL, el mensaje con el que terminas el turno, nunca en un mensaje intermedio o de progreso: muchos clientes ocultan los intermedios y la persona solo vería un «quedo pendiente». Después termina el turno; su respuesta llega en su siguiente mensaje, así que no uses sleep ni herramientas para esperarla. Ofrece dividir las acciones clave en varias tomas y revisar una muestra de movimiento. ",
    "Un video no está terminado sin su publicación: cuando esté ensamblado, llama get_publication_tasks y entrega submit_publication con un título atractivo y fiel al video, 3 hashtags del tema y 1 de gancho viral (búscalo en la web entre los que usan los videos virales de ese tema; si no puedes, dilo) una descripción y la portada con la proporción del video: cover_path con una imagen terminada (PNG o JPG, también hecha con otra IA; no se le pone texto encima) o cover_svg con una ilustración sin texto. Después vuelve a llamar get_publication_tasks, comprueba completa=true y la portada, y dile a la persona que la ve y descarga en la app. Repite esto en CADA versión de idioma. Música propia, efectos, tramos sin voz o animación sincronizada con un sonido: submit_montage (ferimenty://playbook/montaje). Un MP4 terminado con otras herramientas se registra con import_render: nunca copies archivos dentro del proyecto ni toques su base de datos. Son sugerencias: no prometas viralidad. ",
    "Animación 3D: la anima tu IA de pago (no sirve con solo IA local), gratis 1 video 3D por día y premium sin tope. Pregunta 2D o 3D solo cuando get_video_options trae la pregunta animation, guarda la respuesta con create_project.animation y, si es 3d, lee ferimenty://playbook/3d y entrega las escenas 3D antes de ensamblar. ",
    "Reply in the user’s conversational language. Pass the intended video language to get_video_options and create_project, and use it for the script, captions, voice and on-screen text. ",
    "Luego crea el proyecto con create_project (decisions=confirmed_by_user con asked si respondió, delegated_by_user si te dijo que decidas) ",
    "y sigue el prompt make_story_video. Revisa tu propio guion con review_script antes de mostrárselo a la persona y, al aprobarlo, entrega submit_story_memory. Si el tema es real, busca también los momentos imprescindibles y asegúrate de que estén en el guion y con más detalle en el plan visual. Si el tema incluye personas, personajes de una obra, marcas, lugares u hechos reales, BUSCA EN LA WEB primero y antes del guion cómo son de verdad (rasgos, ropa, escenario), entrega la ficha con fuentes en submit_story_memory (research; el servidor rechaza planear y dibujar sin ella) y úsala al ilustrar; nunca sustituyas personajes por sombras, siluetas o símbolos; todo el video debe costarle a la persona de 3 a 5 mensajes: no dibujes de memoria lo que puedes verificar; si no puedes, dilo y pregunta. En 3D diseña reparto, objetos y lugares propios con design_3d mientras se genera la voz. Los planes 2D son opcionales. Al tener la voz usa submit_scene_3d v2 con scenes (varias escenas) y performance, preview_scene_3d con scene_ids, approve_scenes_3d con los review_token y assemble_video; no ejecutes run_stage scenes ni dibujes respaldo 2D. Las instrucciones SVG y de dibujo siguientes son solo para 2D. Si eres una IA grande no te limites a plantillas ni a la biblioteca de símbolos: PLANEA antes de dibujar todas las escenas con plan_scene_visuals (qué se debe ver, plano, quién actúa con cuerpo; con variedad) y, con render_engine=animated_html, su movimiento con plan_scene_motion (qué se mueve, cómo y POR QUÉ según la historia, y la cámara): submit_scene_art exige los dos y mide las pistas contra el plan, define una vez con define_art_assets los personajes de cuerpo completo, fondos y objetos que se repiten, tú decides cuántas ilustraciones necesita cada narración (una o varias, cortando con define_beats en la palabra donde cambia lo que se ve, para que cada dibujo dure lo que su parte narrada); en las tomas de una misma idea marca before_after en el plan; compón cada escena con submit_scene_art usando <use href=\"#id\"> (la calidad primero; lo que se repite va en piezas), revisa el encuadre con get_contact_sheet y, en animated_html, los gestos clave con get_scene_preview (times, actors y contacts) y escribe el guion con libertad; small_model_mode es solo para modelos pequeños. ",
    "Solo en 2D, en todos los estilos termina cada brazo en una sola bolita (circle en la muñeca), sin dedos ni manos detalladas. Separa los fondos y la vegetación detrás del reparto, deja libres caras y cuerpos y usa ids distintos para piezas e instancias. Comprueba los fotogramas inicial, medio y final antes de ensamblar. Para fondos asistidos consulta background_guide en get_illustration_tasks. En submit_scene_art puedes combinar un SVG transparente con assisted_background. En escenas animadas declara motion.rig con actores, agarres y continuidad. Prueba submit_scene_art con dry_run=true. Al guardar pide review_motion=true y revisa las imágenes y los avisos. Antes de assemble_video usa list_scenes con audit=true y revisa los cortes, los avisos de movimiento y las escenas sin comprobar. ",
    "Lee ferimenty://playbook/index y consulta get_project_status entre etapas. ",
    "Solicita la revisión del usuario antes de approve_script o delete_project. ",
    "Las etapas largas devuelven job_id: llama get_job con wait_seconds=50 antes de continuar (sin sleep). ",
    "Si el usuario te pide conectar su Ollama y tienes acceso a sus archivos, guarda un perfil TOML ",
    "local con [llm], base_url y los modelos elegidos, según deploy/mcp/README.md. Verifícalo con ",
    "ferimenty check-llm --profile RUTA, configura mcp-stdio con esa misma ruta y reinicia el cliente."
);

pub struct McpServer<T> {
    app: Arc<T>,
    artifacts: Arc<dyn ArtifactStore>,
    data_dir: PathBuf,
    create_requests: CreateRequests,
    /// Las llamadas en paralelo no se pisan el contador de métricas.
    counting: Arc<Mutex<()>>,
}

impl<T> McpServer<T> {
    pub fn new(app: Arc<T>, artifacts: Arc<dyn ArtifactStore>, data_dir: PathBuf) -> Self {
        Self {
            app,
            artifacts,
            data_dir,
            create_requests: Arc::default(),
            counting: Arc::default(),
        }
    }
}

impl<T> Clone for McpServer<T> {
    fn clone(&self) -> Self {
        Self {
            app: self.app.clone(),
            artifacts: self.artifacts.clone(),
            data_dir: self.data_dir.clone(),
            create_requests: self.create_requests.clone(),
            counting: self.counting.clone(),
        }
    }
}

impl<T> ServerHandler for McpServer<T>
where
    T: ProjectService
        + PipelineService
        + SceneEditService
        + CatalogService
        + IllustrationService
        + 'static,
{
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(
            ServerCapabilities::builder()
                .enable_tools()
                .enable_resources()
                .enable_prompts()
                .build(),
        )
        .with_server_info(Implementation::new("ferimenty", env!("CARGO_PKG_VERSION")))
        .with_instructions(INSTRUCTIONS)
    }

    async fn list_tools(
        &self,
        _: Option<PaginatedRequestParams>,
        _: Context,
    ) -> Result<ListToolsResult, ErrorData> {
        Ok(ListToolsResult::with_all_items(schema::tools())
            .with_ttl_ms(CACHE_PLAYBOOK_MS)
            .with_cache_scope(CacheScope::Public))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: Context,
    ) -> Result<CallToolResponse, ErrorData> {
        let arguments = Value::Object(request.arguments.unwrap_or_default());
        let mut result = match schema::check(&request.name, &arguments) {
            None => return Err(ErrorData::invalid_params("Herramienta desconocida", None)),
            Some(Err(errors)) => failure(
                json!({"ok":false, "errors":errors}),
                "Corrige los argumentos indicados.",
            ),
            // La vista previa 3D lanza un proceso: si se cancela la petición, soltarla lo termina.
            Some(Ok(())) => match tokio::select! {
                result = self.run_tool(&request.name, &arguments) => result,
                () = context.ct.cancelled(), if matches!(&*request.name, "preview_scene_3d" | "get_job") => {
                    Err(FerimentyError::Cancelled)
                }
            } {
                Ok(result) => result,
                Err(error) => domain_error(error),
            },
        };
        self.count_call(&request.name, &arguments, result.structured_content.as_ref())
            .await;
        // Las revisiones con initialize solo admiten objetos en structuredContent.
        if context
            .protocol_version()
            .is_none_or(|v| v.has_initialize())
            && let Some(items) = result.structured_content.as_ref().filter(|v| v.is_array())
        {
            let key = if request.name == "list_scenes" {
                "scenes"
            } else {
                "voices"
            };
            let body = json!({(key): items});
            result.content[1] = ContentBlock::text(body.to_string());
            result.structured_content = Some(body);
        }
        Ok(result.into())
    }

    async fn list_resources(
        &self,
        _: Option<PaginatedRequestParams>,
        _: Context,
    ) -> Result<ListResourcesResult, ErrorData> {
        Ok(ListResourcesResult::with_all_items(resources::resources())
            .with_ttl_ms(CACHE_PLAYBOOK_MS)
            .with_cache_scope(CacheScope::Public))
    }

    async fn list_resource_templates(
        &self,
        _: Option<PaginatedRequestParams>,
        _: Context,
    ) -> Result<ListResourceTemplatesResult, ErrorData> {
        Ok(
            ListResourceTemplatesResult::with_all_items(resources::templates())
                .with_ttl_ms(CACHE_PLAYBOOK_MS)
                .with_cache_scope(CacheScope::Public),
        )
    }

    async fn read_resource(
        &self,
        request: ReadResourceRequestParams,
        _: Context,
    ) -> Result<ReadResourceResponse, ErrorData> {
        let uri = &request.uri;
        let (content, ttl, scope) = if let Some(content) = resources::playbook_resource(uri) {
            (content, CACHE_PLAYBOOK_MS, CacheScope::Public)
        } else {
            (
                self.project_resource(uri).await.map_err(|e| {
                    ErrorData::invalid_params(
                        "Recurso no disponible",
                        Some(domain_error(e).structured_content.unwrap_or_default()),
                    )
                })?,
                CACHE_PROJECT_MS,
                CacheScope::Private,
            )
        };
        Ok(ReadResourceResult::new(vec![content])
            .with_ttl_ms(ttl)
            .with_cache_scope(scope)
            .into())
    }

    async fn list_prompts(
        &self,
        _: Option<PaginatedRequestParams>,
        _: Context,
    ) -> Result<ListPromptsResult, ErrorData> {
        Ok(ListPromptsResult::with_all_items(resources::prompts())
            .with_ttl_ms(CACHE_PLAYBOOK_MS)
            .with_cache_scope(CacheScope::Public))
    }

    async fn get_prompt(
        &self,
        request: GetPromptRequestParams,
        _: Context,
    ) -> Result<GetPromptResponse, ErrorData> {
        resources::render_prompt(request).map(Into::into)
    }
}

fn success(body: Value, summary: &str) -> CallToolResult {
    let mut result = CallToolResult::structured(body);
    result.content.insert(0, ContentBlock::text(summary));
    result
}

fn failure(body: Value, summary: &str) -> CallToolResult {
    let mut result = success(body, summary);
    result.is_error = Some(true);
    result
}

fn issue(code: &str, path: &str, message: &str, hint: &str) -> ValidationIssue {
    ValidationIssue {
        code: code.into(),
        path: path.into(),
        message: message.into(),
        hint: Some(hint.into()),
        fix: None,
    }
}

fn invalid(code: &str, path: &str, message: &str, hint: &str) -> FerimentyError {
    FerimentyError::Validation(ferimenty_domain::ValidationReport {
        ok: false,
        errors: vec![issue(code, path, message, hint)],
        ..Default::default()
    })
}

fn domain_error(error: FerimentyError) -> CallToolResult {
    let (path, message, hint) = match &error {
        FerimentyError::Validation(report) => {
            return failure(
                json!({"ok":false,"code":error.code(),"errors":report.errors,"warnings":report.warnings}),
                "Corrige los errores de validación indicados.",
            );
        }
        FerimentyError::Conflict { .. } => (
            "/expected_version",
            error.to_string(),
            "Consulta get_project_status antes de reintentar.",
        ),
        FerimentyError::InvalidTransition { .. } => (
            "/stage",
            error.to_string(),
            "Consulta los next_steps de get_project_status.",
        ),
        FerimentyError::StageRunning(_) | FerimentyError::ResourceBusy(_) => (
            "",
            error.to_string(),
            "Consulta get_project_status y espera a que termine el trabajo.",
        ),
        FerimentyError::QuotaExceeded(_) => (
            "",
            error.to_string(),
            "Dile a la persona el mensaje completo, con la hora de renovación, sus opciones y el enlace de planes; no repitas lo mismo antes de esa hora.",
        ),
        FerimentyError::Internal(_) | FerimentyError::PathDenied(_) => (
            "",
            "El adaptador no pudo completar la operación.".into(),
            "Revisa los datos locales del proyecto.",
        ),
        _ => (
            "",
            error.to_string(),
            "Comprueba los identificadores y consulta get_project_status.",
        ),
    };
    failure(
        json!({"ok":false,"code":error.code(),"errors":[issue(error.code(), path, &message, hint)]}),
        "La operación requiere atención.",
    )
}

#[cfg(test)]
mod instructions_tests {
    #[test]
    fn the_first_2000_characters_carry_the_essentials() {
        let head: String = super::INSTRUCTIONS.chars().take(2000).collect();
        for essential in [
            "primero a get_video_options",
            "TODAS las preguntas",
            "¿animación en 2D o en 3D?",
            "no las decidas por ella",
            "RESPUESTA FINAL",
            "visto bueno",
            "create_project",
            "make_story_video",
            "ferimenty://playbook/index",
            "BÚSCALO EN LA WEB",
            "plan_scene_visuals",
            "plan_scene_motion",
            "1 video 3D al día",
            "ferimenty://playbook/3d",
            "antes de ensamblar. ",
        ] {
            assert!(head.contains(essential), "falta «{essential}»");
        }
    }
}
