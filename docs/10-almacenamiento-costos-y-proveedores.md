# 10 - Almacenamiento, costos y proveedores (VPS único y correo transaccional)

> Alcance: solo documentación. Premisa: **todo corre en UN SOLO VPS** (sin GPU, sin servidores dedicados, sin Mac). Este documento no modifica 03, 04 ni 06; propone parámetros que esos documentos deberán absorber.
> Fecha de la investigación: **2026-11-17**. Todos los precios son de esa fecha y proceden casi siempre de agregadores y blogs, no de las páginas oficiales (salvo donde se indica). **Antes de pagar, confirmar en la página oficial del proveedor.**
>
> Marcas: **[V]** verificado en fuente (la fuente se nombra; "oficial" = página del proveedor leída directamente; "secundaria" = blog/agregador, puede estar desactualizada); **[C]** conocimiento previo, no re-verificado hoy; **[E]** estimación propia, a sustituir con medición (doc 08).

---

## 0. Resumen ejecutivo

1. **VPS**: la decisión la toma el benchmark de 08, no este documento. Candidatos por calidad/precio: Hetzner CX53 (x86, 16 vCPU / 32 GB, ~30 EUR) y CAX41 (ARM, ~41 EUR) si hay stock; Contabo Cloud VPS 40 u OVH VPS-4 si se prefiere mucha RAM barata a costa de CPU compartida variable. Para beta: 32 GB de RAM, 250-320 GB de disco. Contratar mes a mes.
2. **Disco**: la reserva fija realista no son 50 GB sino **~70 GB** (rango 60-80). Cuota por usuario = `(D - R - M) / N`; con D=320-400 GB y 20 usuarios salen 10-13 GB por usuario. Cuota por defecto de la beta: **5 GB** (sobra margen) ampliable por pasos.
3. **Costos**: el VPS cuesta ~35-50 EUR/mes todo incluido; con 20 usuarios gratis son ~2 EUR por usuario. Punto de equilibrio con un plan básico de 5 EUR: **~8 pagantes** por VPS.
4. **Correo**: **Purelymail no es adecuado como proveedor de la app** (sus términos prohíben listas y publicidad, su tope es 3000/día, y un baneo te dejaría sin tus propios buzones). Recomendación: **Resend (gratis) como primario + Brevo (gratis, 300/día) o Amazon SES como respaldo**, detrás de un puerto `Mailer` con conmutación automática y cola priorizada. El login ya está decidido (contraseña + código por correo para todos), así que el correo es parte del camino de acceso: si ningún proveedor responde, el login falla cerrado (no hay degradación a TOTP). Volumen y cobertura con ese flujo: §4.3.

---

## 1. VPS: opciones para este perfil

Perfil de carga (de 03): inferencia CPU de Qwen3-4B (8B opcional), TTS ligero, 1-2 Chromium, ffmpeg, Mongo, ~10 usuarios simultáneos con cola. Requisitos mínimos [E, de 03 §5]: **~14 GB de RAM con 4B, ~18-20 GB con 8B**; el factor decisivo para tok/s es el **ancho de banda de memoria por VM** y la CPU sin robo ("steal"). Por tanto: 16 GB queda sin holgura; **32 GB es el mínimo cómodo**. Tráfico: 20 usuarios x 20 videos x 20 MB = ~8 GB/mes [E]; cualquier plan sobra, el ancho de banda de descarga solo importa si un video se viraliza (enlaces firmados de corta vida lo limitan).

### 1.1 Tabla comparativa (precios mensuales sin IVA salvo nota; 2026-11-17)

| Opción | vCPU / RAM / NVMe | Tráfico | Precio mensual | Tipo de CPU | Notas y fuente |
|---|---|---|---|---|---|
| **Hetzner CX53** (x86, Cost-Optimized) | 16 / 32 GB / 320 GB | 20 TB (UE) | **29.49-29.99 EUR** | Compartida | [V, secundaria: agentdeals, eucloudcost, betterstack; el rango es por IPv4 y fecha]. Una fuente marca la línea Cost-Optimized como **no disponible para pedir** [V, secundaria; comprobar stock] |
| **Hetzner CAX31** (ARM Ampere) | 8 / 16 GB / 160 GB | 20 TB | 20.99-21.49 EUR | Compartida | [V, secundaria]. 16 GB queda justo para 4B |
| **Hetzner CAX41** (ARM Ampere) | 16 / 32 GB / 320 GB | 20 TB | **40.99-41.49 EUR** | Compartida | [V, secundaria]. Sin benchmark público de Qwen3-4B en CAX [V, ausencia] |
| Hetzner CCX23 / CCX33 (dedicada) | 4 / 16 GB; 8 / 32 GB | 20 TB | 85.99 / 138.49 EUR | **vCPU dedicadas** | [V, secundaria: subieron ~120-170 % el 15-jun-2026]. Fuera de presupuesto |
| **Contabo Cloud VPS 30 / 40** | 8 / 24 GB / 200 GB; 12 / 48 GB / 250 GB | "Ilimitado" con uso justo o 32 TB (fuentes en conflicto) | ~14 / ~25 EUR (7.95-26.95 USD en otra fuente) | Compartida, sobreventa conocida | [V, secundaria, precios y tráfico en conflicto]. Mejor RAM por euro; rendimiento de disco y CPU "inconsistente bajo carga sostenida" según una reseña |
| **OVHcloud VPS-4 / VPS-5** | 12 / 48 GB / 300 GB; 16 / 64 GB / 350 GB | Ilimitado | **36.99 / 54.99 EUR** | Compartida | Precios [V, oficial: blog de OVHcloud, vigentes desde abril 2026]; specs [V, secundaria]. VPS-3 (8 / 24 GB / 200 GB) 19.99 EUR |
| **Netcup VPS 2000 G12.5** | 8 / 16 GB / 256 GB | Sin medir, uso justo, puerto 2.5 Gbps | 26.01 EUR (mensual); 19.23 EUR (24 meses) | Compartida | [V, secundaria: netcupvoucher, verificada 13-nov-2026]. G12 (512 GB) fue reemplazada el 22-sep-2026; los contratos viejos no suben |
| **Netcup RS 2000 G12.5** (root server virtual) | 8 / 16 GB / 256 GB | Uso justo | 39.33 EUR (mensual); 34.20 EUR (12 meses) | **Núcleos dedicados** Zen 5 | [V, secundaria]. Única opción "dedicada" a precio razonable, pero 16 GB |
| **Hostinger KVM 8** | 8 / 32 GB / 400 GB | 32 TB | ~25.99 USD (promo 24 meses); **renovación ~49.99 USD** | Compartida, valorada baja en un benchmark | [V, secundaria]. Cuidado con la renovación; KVM 4 (4 / 16 GB / 200 GB) ~12.99 USD promo |
| **DigitalOcean** Droplet 8 vCPU / 16 GB | 8 / 16 GB / 320 GB | 6 TB | 96 USD (CPU-Optimized 168 USD) | Compartida | [V, secundaria]. **Pésima relación precio/prestación** para esta carga; descartar |
| Otros [C, no verificados hoy] | Oracle Cloud ARM "Always Free" (hasta 4 OCPU / 24 GB), Scaleway, Vultr, IONOS | | | | El free tier de Oracle ofrece mucha RAM gratis pero con stock escaso y reclamación de instancias inactivas: sirve solo para staging; no como producción |

### 1.2 Ventajas y riesgos relevantes

- **CPU compartida y "steal"**: en Hetzner (CX/CPX/CAX) y Contabo/OVH/Hostinger los vCPU se comparten. Hetzner no expone el steal al cliente [V, secundaria: foros], pero se mide desde dentro con `mpstat`/`top`. Un foro afirma que bajo carga sostenida al 100 % las CPU AMD compartidas se limitan al ~33 % por vCPU [V, **no oficial, sin confirmar**]. La inferencia de LLM es justamente carga sostenida: **hay que medirlo** (doc 08) durante una hora completa, no 2 minutos. Umbral de alarma: steal sostenido >10 % [V, secundaria].
- **Subidas de precio**: Hetzner subió dos veces en 2026 (abril y 15-jun) y la línea barata puede estar sin stock [V, secundaria]. Netcup subió 40-110 % en servidores nuevos G12.5 [V, secundaria]. Hostinger: el precio de renovación es 2x el promocional. => contratar **mensual** y mantener Docker portable (04).
- **Puerto 25**: Hetzner bloquea 25 y 465 salientes en cuentas nuevas hasta tener una factura pagada y abrir ticket [V, secundaria]. El puerto 587 suele estar abierto. No afecta si se usa una API HTTPS de correo (recomendado, sección 4).
- **ARM (CAX)**: mejor precio por vCPU; llama.cpp usa NEON, pero hay -17 % por hilo frente a x86 en un hilo [03, V] y no hay medición de LLM [V, ausencia]. Comparar con `llama-bench` en las horas de prueba (se factura por hora en Hetzner).
- **Ubicación**: UE (Falkenstein, Núremberg, Helsinki) incluye 20 TB; en EE. UU. solo 1 TB [V, secundaria]. Elegir según la latencia de los usuarios y el RGPD (datos en la UE).
- **Disco**: un solo VPS significa un único punto de fallo para datos. Los backups deben salir del VPS (05 §11): Storage Box BX11 de Hetzner ~3.20 EUR/mes por 1 TB [V, una fuente secundaria] o S3 compatible.

### 1.3 Recomendación

| Etapa | Recomendación | Motivo |
|---|---|---|
| **Antes de comprar** | Ejecutar `08-plan-de-benchmarks.md` en **2-3 candidatos de pago por horas** (CX53, CAX41; y uno de Contabo/OVH mensual si el reembolso lo permite). El benchmark decide: tok/s sostenidos 60 min, steal, I/O de disco, videos/hora | Los tok/s de 03 son [E] |
| **Beta cerrada (20 usuarios)** | **Hetzner CX53 (x86, 32 GB, 320 GB)** si hay stock; alternativa **CAX41** si el benchmark ARM sale al menos igual; alternativa de RAM barata: **Contabo VPS 40 u OVH VPS-4** (48 GB, permite 8B y más cache) si el steal medido es bajo | Mejor precio/prestación con proveedor serio; 32 GB cabe 4B + margen |
| **Crecimiento** | Segundo VPS idéntico solo para IA ("worker pull", 03 §8.2) y dejar el primero con plataforma + Mongo; no pasar a CCX (precio x3) salvo que el steal lo exija | Escala horizontal con el mismo código; coste lineal |
| **Si el benchmark sale mal** | Reducir a 4B-instruct con plantillas y avisar ETA honesta; no comprar "más grande" sin medir | Evitar gasto por fe |

---

## 2. Almacenamiento: política de reparto de disco

### 2.1 Reserva fija R: ¿bastan 50 GB?

Desglose [E, apoyado en 03 §5 y 05]:

| Concepto | GB | Base |
|---|---|---|
| SO + paquetes + actualizaciones | 5 | Debian/Ubuntu server con herramientas |
| Imágenes Docker (Rust x3, llama-server, Chromium, ffmpeg, Mongo, proxy) y caché de capas viejas | 10 | 03: 6-10 GB; con capas anteriores para rollback, 10 |
| Modelos GGUF: Qwen3-4B-Instruct 2.5 + 4B-Thinking 2.5 + (opcional 8B de código 5) | 5-10 | 03 §2 [V parcial] |
| TTS (Pocket) + alineador (wav2vec2 ONNX) + caché de embeddings | 2-3 | [E] |
| Mongo (datos, índices, journal, oplog; 20-100 usuarios) | 3-5 | 05: dump < 1 GB [E]; oplog y WiredTiger necesitan 2-3x |
| Logs (Docker, proxy, app) con rotación | 3-5 | [E] |
| Staging local de backups (`mongodump` y caché de restic) | 3-5 | 05 §11 |
| Swap / zram de respaldo | 4 | 03 §5 |
| Trabajo temporal (PNG, wav, clips) de trabajos en curso: 150 MB x 3 concurrentes + residuos del recolector | 2-5 | 03: 50-150 MB por video |
| **Subtotal** | **~40-58** | |
| Holgura de sistema de archivos (ext4/xfs no debe pasar de ~85-90 %, actualizaciones, `docker pull` de la nueva imagen junto a la vieja) | +10-15 | Regla práctica [C] |
| **R recomendada** | **~70 GB** (rango 60-80) | |

Conclusión: **50 GB no bastan con holgura** (sí caben justos, 40-58 GB brutos, pero sin espacio para actualizar imágenes ni para crecimiento). Usar `R = 70 GB` como parámetro, revisable tras medir `du` en la beta. Con el 8B además de los dos 4B, ir a 80 GB.

### 2.2 Fórmula de cuota

Parámetros:
- `D`: disco total del VPS (GB, el que ve `df`, descontando que el "320 GB" comercial rinde ~300 GiB útiles).
- `R`: reserva fija (70 GB).
- `M`: margen operativo para trabajos en curso, papelera de 7 días y picos = `max(0.15 x D, 30 GB)`.
- `N`: usuarios autorizados (beta: 20).
- `S`: sobreventa (overcommit) permitida, `S = 1.0` en beta cerrada (todas las cuotas garantizadas); en abierta, `S = 1.5-2.5` [E: el uso real suele ser 20-40 % de la cuota].

```
Q = (D - R - M) / N                        # cuota garantizada por usuario (S = 1)
Q_asignable = S x (D - R - M) / N          # con sobreventa, vigilando el uso total
Condicion de alarma: uso_total > 0.85 x (D - R)  ->  pausar nuevas generaciones (2.7)
```

| D (GB) | R | M (15 %, mín. 30) | Disponible (D-R-M) | Q con N=20 | Q con N=50 (S=1) | Q con N=100 (S=2) |
|---|---|---|---|---|---|---|
| 200 | 70 | 30 | 100 | **5.0 GB** | 2.0 GB | 2.0 GB |
| 400 | 70 | 60 | 270 | **13.5 GB** | 5.4 GB | 5.4 GB |
| 500 | 70 | 75 | 355 | **17.75 GB** | 7.1 GB | 7.1 GB |
| 1000 | 70 | 150 | 780 | **39.0 GB** | 15.6 GB | 15.6 GB |

Notas: los VPS de la sección 1 traen 200-400 GB de serie; más espacio se compra como volumen adjunto (Hetzner Volumes ~0.05 EUR/GB/mes [E, no verificado]) o con el siguiente plan. D=1000 solo se justifica con volumen externo.

### 2.3 Cuota por defecto

- **Beta cerrada, 20 usuarios autorizados: 5 GB por usuario** (`quota_default_bytes = 5 x 2^30`) aunque D permita 13 GB: deja ~60 % del disco libre como reserva de crecimiento y para ampliaciones; el administrador puede subir a un usuario (`usuarios.limites.almacenamiento_bytes`, ver 05 §3.1).
- **Abierta**: `Q = 2 GB` gratis (05 §4.2 ya sugería 2 GB [E]).
- **Planes** (propuesta, ver sección 3): básico 10 GB, ampliado 40 GB, bloques extra de 10 GB.

### 2.4 Tamaño de un proyecto típico y traducción a nº de videos

Supuestos [E, a medir en beta]: video de 60-90 s, 10-12 escenas, 1080x1920.

| Artefacto | Tamaño | Base |
|---|---|---|
| PNG por escena | ~0.2 MB (184 KB en el ejemplo de 05 §3.9) | Gráficos HTML/CSS/SVG compresibles; con ilustración compleja hasta 0.6 MB |
| 12 PNG vigentes | ~2.5 MB | |
| Versiones previas de escenas regeneradas (hasta 10 por escena, 05 §3.8) | +1-3 MB | Podar a 3 con PNG; el resto solo spec |
| Audio WAV 24 kHz mono 16 bit (90 s) | ~4.3 MB (48 KB/s) | Con Opus/FLAC: 0.7-2 MB. **Guardar como Opus** y generar WAV solo al ensamblar |
| `words.json`, spec, guion | < 0.2 MB | |
| **Proyecto sin video** | **~5-9 MB** (usar 8 MB) | |
| MP4 final | 10-30 MB (03); usar 15 MB | libx264 `stillimage` |
| **Proyecto con video vigente** | **~23 MB** | |
| Muestra de voz (30 s WAV) + embedding | ~1.5 MB | 05 §3.10 |

Traducción a videos (cada proyecto con 1 video; con retención de video de 21 días, solo los de las últimas 3 semanas ocupan los 15 MB; el resto cuesta 8 MB):

| Cuota | Proyectos totales almacenados (a 8 MB) | Videos MP4 vigentes a la vez (a 15 MB, además de lo anterior) | Cabida "todo con video" (a 23 MB) |
|---|---|---|---|
| 2 GB | ~250 | ~130 | ~85 |
| 5 GB | ~600 | ~330 | ~215 |
| 10 GB | ~1250 | ~660 | ~430 |
| 40 GB | ~5000 | ~2600 | ~1700 |

Un usuario muy activo (60 videos/semana, tope duro de 03) produce 60 x 15 MB = 0.9 GB/semana de MP4, es decir ~2.7 GB en la ventana de 21 días: **cabe en 5 GB**. Conclusión: la cuota de disco rara vez será el cuello de botella; sí lo es el cómputo.

### 2.5 Expiración de proyectos y assets (ajuste a las retenciones de 05 §9.1)

| Dato | 05 (propuesta actual) | Propuesta de este documento | Motivo |
|---|---|---|---|
| `video_final` | 21 días | **21 días por defecto; "fijar" hasta 3 videos sin límite de tiempo (cuentan en la cuota)**; aviso a los 14 y a los 19 días (con enlace de descarga) | Es el mayor consumidor (15 MB vs 8 MB del resto) y el usuario puede descargarlo |
| `voces_referencia` (`tipo = propia`) | 180 días tras último uso, aviso a 150 | **Mantener.** Pesa ~1.5 MB; la restricción es de privacidad, no de disco. Las 2 voces `incluida` (~25 MB de embeddings y muestras de 10 s, doc 12 §3.1) no caducan, son activos del sistema y **no cuentan en la cuota de ningún usuario** | Dato sensible (solo propias) |
| `video_final` con `estado = retenido` (voz denunciada, doc 13 §8.4) | (no definido) | **Congelar `expira_en`** mientras dure el caso (tope 60 días) y excluirlo del recolector; cuenta en la cuota del usuario; al liberarlo se recalcula `expira_en` con lo que restaba, o se borra si el caso procede | No perder la evidencia ni castigar al usuario si no procede |
| Proyectos activos | Aviso a 12 meses sin acceso, borrado a 18 | **Mantener 18 meses, con una fase intermedia "archivado" a los 90 días sin acceso**: se borran PNG, audio y video (todo regenerable desde spec/guion, KB) y queda spec + guion (~0.2 MB); regenerar cuesta cómputo | Casi todo el peso en disco desaparece, pero el usuario no pierde su idea; el borrado final a los 18 meses se vuelve inocuo |
| Borradores sin terminar (nunca llegaron a ensamblar) | (no definido) | **30 días sin actividad: archivar**; **120 días: borrar** | Evita acumulación de pruebas |
| Papelera | 7 días | **Mantener**, y el espacio de la papelera cuenta en la cuota hasta purgarse | Evita el abuso "borro y subo" |
| `escena_versiones` | Últimas 10 | **PNG de las últimas 3; spec de 10** | Reduce 1-3 MB por proyecto |
| Cuenta sin verificar | 7 días | Mantener | |

### 2.6 Avisos y qué pasa en el límite

Principios: **nunca borrar sin aviso previo ni fuera de las reglas publicadas; nunca perder una descarga ya hecha**.

| Umbral de la cuota | Acción | Canal |
|---|---|---|
| 80 % | Aviso informativo y lista de lo más pesado (videos por expirar, borradores) | Banner en el front; correo tipo `aviso` (prioridad baja, 1 por semana como máximo) |
| 90 % | Aviso fuerte con botones "descargar y borrar" | Banner; correo |
| 100 % | **Bloquear nuevas generaciones que crean archivos** (nuevo proyecto, regenerar escena/audio/video, subir voz). **Permitido**: ver, descargar, editar texto, borrar, fijar | Mensaje de error de dominio `CuotaAlmacenamientoExcedida` con cifras y acciones |
| Trabajo en curso al llegar | Se reservan bytes al encolar (estimación 30 MB por proyecto + 15 MB por video); si la reserva falla, no se encola. Un trabajo ya encolado **siempre termina** (la reserva está garantizada) | Ver 2.8 |
| Vencimiento de videos | Siempre con aviso previo de 7 días (y de 2 días) | Correo `aviso`; si el correo no está disponible, banner al iniciar sesión |

Otras reglas: el banner en el front es el canal fiable (no depende del proveedor de correo, sección 4); el correo es adicional. Los avisos de cuota cuentan contra el presupuesto de correo de su tipo (4.6) y se agrupan en un resumen semanal.

### 2.7 Guarda global de disco

Independiente de las cuotas individuales, un `DiskProbe` (`statvfs` sobre el volumen de datos) cada minuto:

| Uso del disco | Acción |
|---|---|
| < 75 % | Normal |
| 75-85 % | Alerta al administrador; el recolector sube su frecuencia de 1 h a 10 min; poda de caches de Docker |
| 85-92 % | **Pausar encolado de nuevos proyectos** (los trabajos en curso terminan); mensaje "mantenimiento"; alerta crítica |
| > 92 % | Parar escrituras de assets, solo lectura/descarga; intervención manual (ampliar volumen) |

No se borran datos de usuario como medida de emergencia: se amplía el volumen. (Esto es lo que justifica el margen M.)

### 2.8 Diseño técnico en el hexágono

**Dominio** (`ferimenty-domain`): tipos `Bytes`, `CuotaAlmacenamiento { limite, usado, reservado }`, política pura `PoliticaAlmacenamiento { quota_default, umbrales: [0.8, 0.9, 1.0], expiracion: {...} }` con funciones `puede_reservar(cuota, bytes) -> Result<(), CuotaExcedida>` y `siguiente_aviso(cuota, avisos_previos) -> Option<Umbral>`. Sin IO; pruebas de propiedades: `usado + reservado <= limite` siempre.

**Puerto** (`ferimenty-ports`, saliente) `StorageQuota`:

```rust
trait StorageQuota {
    async fn reservar(&self, usuario: UserId, bytes: Bytes, ref_: ReservaRef) -> Result<Reserva, CuotaExcedida>;
    async fn confirmar(&self, reserva: Reserva, bytes_reales: Bytes) -> Result<()>; // al escribir el asset
    async fn liberar(&self, reserva: Reserva) -> Result<()>;                         // fallo o cancelacion
    async fn registrar_borrado(&self, usuario: UserId, bytes: Bytes) -> Result<()>;  // recolector
    async fn estado(&self, usuario: UserId) -> Result<CuotaAlmacenamiento>;
    async fn recalcular(&self, usuario: UserId) -> Result<CuotaAlmacenamiento>;       // reconciliador
}
```

Adaptadores: `mongo` (real) y `memory` (fake) con suite de conformidad (patrón de 04 §9). El puerto `ObjectStore`/`AlmacenArchivos` llama a `confirmar` tras el `rename` atómico y a `registrar_borrado` tras borrar.

**Contabilidad de bytes en Mongo** (05 §6.3 "contadores con tope sin transacción"): campo embebido en `usuarios`:

```
almacenamiento: { usado_bytes, reservado_bytes, limite_bytes|null, aviso_umbral_enviado: 0|80|90|100, actualizado_en }
```

Reserva atómica, sin transacción:

```
updateOne({_id: u, $expr: {$lte: [{$add: ["$almacenamiento.usado_bytes","$almacenamiento.reservado_bytes", X]}, "$almacenamiento.limite_efectivo"]}},
          {$inc: {"almacenamiento.reservado_bytes": X}})   // matched=0 => CuotaExcedida
```

Confirmar: `$inc reservado -X, usado +real` en un solo update. La **fuente de verdad** sigue siendo `assets.bytes` (índice `{propietario_id, tipo}` ya existente en 05 §3.9); el contador es una caché. `cuotas_uso.almacenamiento_bytes` (hoy `null`) recibe una foto diaria para el panel.

**Reconciliador nocturno** (tarea del planificador con lease de líder, junto al recolector): por usuario, `aggregate` sobre `assets` (`estado ∈ {listo, por_borrar}`) -> corrige deriva del contador; compara con `du` del árbol `usuario_id/` y registra discrepancias (huérfanos); expira reservas con más de 2 h sin confirmar (job muerto).

**Recolector** (05 §9.1, extendido): fases `archivar` (borrar PNG/audio/video de proyectos inactivos conservando spec) y `expirar` (videos vencidos, papelera, huérfanos); cada borrado: marcar `por_borrar` -> borrar archivo -> borrar documento -> `registrar_borrado`; idempotente. Emite eventos `AvisoVencimientoVideo` (7 y 2 días antes) y `UmbralCuotaCruzado`, que el caso de uso traduce en banner y en un `Mailer.enviar(Tipo::Aviso, ...)`.

**API**: `GET /me/quota` (ya existe en 04 §8) devuelve `{almacenamiento: {usado, reservado, limite}, computo: {...}}`; error `409/413`-like de dominio `CUOTA_ALMACENAMIENTO` con `acciones_sugeridas`. Admin: `PATCH /admin/users/{id}` cambia `limite_bytes`.

**Cuotas de pago**: el límite efectivo es `max(plan.limite, usuario.limites.almacenamiento_bytes) + bloques_extra x 10 GB`; los bloques los fija el administrador (o un proveedor de pago futuro) y quedan en `auditoria_admin`.

---

### 2.9 Cifrado por archivo de voces, videos retenidos y backups (doc 13, 06 VOZ-05)

- **Cifrado por archivo para el borrado criptográfico de voces.** Cada muestra normalizada y cada derivado (embedding, caché TTS) de una voz `propia` se guarda cifrado (AEAD, p. ej. XChaCha20-Poly1305 o AES-256-GCM) con una **clave de datos propia por archivo**, envuelta con una clave maestra del servidor (secretos, 06 SEC) y guardada junto al metadato (`assets.almacen.clave_envuelta`). Borrar una voz, o cerrar un caso de denuncia que procede, **destruye esa clave**: el archivo (y sus copias en workers, caché y backups) queda ilegible aunque la copia siga existiendo; el borrado físico es el complemento, no la garantía. El worker `tts` descifra en memoria o en un `tmpfs` y nunca deja el claro en disco. Las voces `incluida` **no** se cifran por archivo (no son datos personales). Coste: un descifrado por uso, despreciable frente a la síntesis. Las claves por archivo se respaldan **solo** en la BD, que tiene su propia rotación (<= 35 días); al restaurar, las claves de voces borradas no vuelven (lápidas, 05 §11).
- **Videos retenidos.** Un video `retenido` conserva su archivo y su `expira_en` queda congelado (05 §3.9, `retencion_restante_seg`); el recolector de `expirar` lo salta y el reconciliador nocturno lo cuenta en `usado_bytes`. Tope de 60 días por caso: al vencer sin decisión, lo decide un humano (alerta). Presupuesto de disco: se asume < 1 % de los videos retenidos a la vez; basta la holgura de §2.7.
- **Rotación de backups con reaplicación de lápidas.** Los backups (<= 35 días) incluyen `borrados`, `correos_bloqueados` y `huellas_bloqueadas`; al restaurar se unen con los actuales y se reaplican las lápidas de cuentas y de voces (doc 13 §4.3) **antes** de abrir el servicio. El borrado de archivos de voz en backups se cumple por rotación y por la destrucción de la clave por archivo (la copia restaurada no se puede descifrar).

## 3. Modelo económico

### 3.1 Costos del sistema (un VPS)

```
F = C_vps + C_backup + C_dominio + C_correo + C_otros
```

Estimación mensual [E sobre precios V de §1 y §4]:

| Concepto | EUR/mes | Nota |
|---|---|---|
| VPS (CX53 29.99 / CAX41 41.49 / Contabo VPS 40 ~25) | 25-41 | Sección 1 |
| IPv4 | 0-0.5 | Algunos planes lo incluyen |
| Backup externo (Storage Box 1 TB) | ~3.2 | [V, una fuente secundaria] |
| Dominio (prorrateado) | ~1-1.5 | [E] |
| Correo transaccional | 0 (gratis) | Sección 4 |
| Monitoreo (Uptime externo gratis, Prometheus local) | 0 | |
| Volumen extra de disco si hace falta | 0-5 | [E] |
| **F (1 VPS)** | **~30-50** | Usar 40 como referencia |
| IVA | No incluido | Depende del domicilio fiscal del dueño; decidir |

### 3.2 Fórmulas

```
a  = usuarios activos / registrados        # [E] 0.3-0.6 en una beta; medir con uso_eventos
A  = N x a                                  # activos reales
costo_por_activo = F / A
P_basico_minimo = F x (1 + m) / (A_pagantes x (1 - f))     # f = comision de pago (~3 % + 0.25 EUR [C]), m = margen del dueño
N_equilibrio = ceil( F / (p x (1 - f) - v) )               # pagantes necesarios; v = costo variable por pagante (~0.2 EUR: disco + correo) [E]
```

Capacidad (limita cuándo hace falta el segundo VPS) [E, de 03 §4]: 4-6 videos/hora en CAX41/CX53 con 4B => ~2900-4300 videos/mes al 100 % de uso; con utilización objetivo de 50 % => **~1400-2100 videos/mes por VPS**. Con 8 videos/mes por usuario activo => **~175-260 usuarios activos por VPS en volumen**, pero la cola en horas pico limita antes (ver 3.5). Costo marginal por video ≈ `F / videos_mes` = 40 / 1700 ≈ **0.02-0.03 EUR** [E].

### 3.3 Planes propuestos (precios de ejemplo para el modelo; decisión del dueño)

| Plan | Precio | Almacenamiento | Cómputo (cuota blanda 24 h) | Peso en cola |
|---|---|---|---|---|
| Beta gratis (20 autorizados) | 0 | 5 GB | ~20 min de video/día (03 §7) | 1 |
| Gratis abierto | 0 | 2 GB | ~10 min/día | 1 |
| Básico | 5 EUR/mes | 10 GB | ~40 min/día | 2 |
| Ampliado | 12 EUR/mes | 40 GB | ~120 min/día; videos fijados 10 | 4 |
| Bloque extra | 1.5 EUR/10 GB | +10 GB | | |

### 3.4 Escenarios

Supuestos: `a = 0.5`, comisión de pago f = 5 % (todo en el ingreso), IVA aparte. "Mezcla" = usuarios por plan. Nº de VPS según capacidad medida en la beta.

| Escenario | Mezcla (gratis / básico / ampliado) | VPS | F (EUR) | Ingreso bruto | Ingreso neto (95 %) | Margen del dueño | Costo por activo (F/A) |
|---|---|---|---|---|---|---|---|
| **20 usuarios beta gratis** | 20 / 0 / 0 | 1 (CX53) | ~40 | 0 | 0 | **-40** (inversión) | 40/10 = **4.0** |
| **20 usuarios con 8 pagando básico** | 12 / 8 / 0 | 1 | ~40 | 40 | 38 | -2 (≈ equilibrio) | 4.0 |
| **50 usuarios** | 30 / 15 / 5 | 1 (CAX41) | ~50 | 75 + 60 = 135 | 128 | **+78** | 50/25 = 2.0 |
| **100 usuarios** | 50 / 35 / 15 | 2 (1 plataforma + 1 IA, o 2 iguales) | ~95 | 175 + 180 = 355 | 337 | **+242** | 95/50 = 1.9 |
| 100 usuarios, solo 10 % pagan | 90 / 8 / 2 | 2 | ~95 | 40 + 24 = 64 | 61 | **-34** | 1.9 |

Lectura:
- **Punto de equilibrio** con 1 VPS de F=40 y plan básico de 5 EUR: `40 / (5 x 0.95 - 0.2)` = **~9 pagantes** (fórmula 3.2); con el plan ampliado de 12: ~4. Una conversión del 15-25 % basta; por debajo del 10 % el servicio gratis lo subsidia el dueño (última fila).
- El costo real de la beta es ~40 EUR/mes fijo, independiente de que sean 5 o 20 usuarios: **vale la pena llenarla** de usuarios activos para obtener datos.
- Los precios de planes son hipotéticos y no están validados con ningún usuario [E]; ajustar a lo que la gente pague.

### 3.5 "Sin límite de consumo de momento" de forma sostenible

"Sin límite" = **sin tope duro que corte al usuario honesto**, pero con límites blandos que protegen el sistema (ya definidos en 03 §7 y 04 §4.6; aquí se añaden parámetros):

1. **Una concurrencia por usuario** (1 trabajo en ejecución, hasta 5 en cola); el resto espera. Evita acaparar el único VPS.
2. **Cola justa ponderada** (`vt`) y cuota blanda de 24 h: superarla degrada la prioridad, no bloquea.
3. **Cuota blanda dinámica** [propuesta]: umbral = `base x clamp(1, 3, 0.5 / utilizacion_ultimas_6h)`. Con el sistema ocioso, el usuario "sin límite" puede generar más; con la cola cargada, vuelve al umbral base. Así el consumo es ilimitado cuando hay capacidad sobrante y justo cuando no.
4. **Tope duro anti-abuso** conservado (~60 videos/día), con revisión manual.
5. **ETA honesta** en el front (04 §4.6) y horarios valle: trabajos de baja prioridad se ejecutan de noche.
6. **Transparencia**: el panel muestra su uso contra la cuota blanda y la espera estimada.

### 3.6 Cuándo escalar

| Señal medida (métricas de 04 §10) | Umbral [E] | Acción |
|---|---|---|
| Espera mediana en cola | > 10 min sostenida en hora pico, o p95 > 30 min | Añadir 2.º VPS de IA (worker pull); no subir la cuota |
| Utilización de CPU del LLM | > 60-70 % en 7 días | Igual |
| Steal | > 10 % sostenido | Cambiar de proveedor/tipo (dedicada) o mover a otro host |
| Disco | > 75 % de `D - R` | Ampliar volumen; revisar retenciones |
| RAM | swap en uso sostenido | Plan de 32/48 GB o reducir paralelismo |
| Usuarios activos | > 40-50 | Planificar 2.º VPS |
| Pagantes | >= N_equilibrio durante 2 meses | Contratar anual (descuento) solo entonces |

---

## 4. Correo transaccional

### 4.1 ¿Sirve Purelymail?

Hechos:
- **Límite de envío externo**: ~3000 mensajes/día o 300 a la vez por cuenta; el propio texto dice que existe para disuadir al spam y "el uso para marketing". Puede subirse bajo petición con necesidad legítima [V, oficial: purelymail.com/docs/faq]. La cifra "300 a la vez" no está documentada como concurrencia SMTP [V, secundaria: issue de GitHub].
- **Términos**: prohíben "junk mail, spam, mailing list emails, or any other forms of unsolicited emails", enviar "for the purposes of advertising, phishing, spreading malware or viruses" y el "domain reputation warming"; pueden **suspender o terminar el servicio sin causa ni aviso**, y los pagos no son reembolsables [V, oficial: purelymail.com/termsofservice]. Los términos **no mencionan envío automatizado**. La página principal dice que el correo transaccional a clientes "es generalmente aceptable", mientras que publicidad y listas no [V, secundaria: citada por reseñas, no la pude leer directamente].
- **Envío por SMTP** (smtp.purelymail.com 465 TLS / 587 STARTTLS) [V, oficial FAQ]. No encontré API HTTP de envío ni webhooks de rebotes/quejas ni analítica [C, no verificado].

Valoración: **permitido de forma ambigua para códigos A2F y verificaciones; no permitido para anuncios** (son marketing/difusión). Riesgos: (1) una queja por spam o un patrón de ráfagas podría suspender la cuenta y **dejar al dueño sin sus buzones** (mezcla de riesgos); (2) reputación de IP compartida con buzones; (3) sin señales de rebote para limpiar listas. Recomendación: **no usarlo como proveedor de la app**. Como mucho, y solo tras escribir a su soporte y recibir autorización por escrito, como **tercer respaldo exclusivamente para códigos A2F** de volumen mínimo. Los buzones personales del dueño siguen en Purelymail; la app usa un **subdominio propio** (p. ej. `mail.<dominio>`) para aislar la reputación.

### 4.2 Comparativa de proveedores (2026-11-17)

| Proveedor | Plan gratis | De pago de entrada | Entregabilidad / notas | Cubre (usuarios, ver 4.4) |
|---|---|---|---|---|
| **Resend** | **3000/mes y 100/día**, 3 dominios, retención de 30 días; sin sobrecoste: los envíos fallan al llegar al tope [V, oficial: resend.com/pricing] | Pro 20 USD = 50 000/mes (35 USD = 100 000); extra 0.90 USD/1000, sin tope diario [V, secundaria] | API HTTPS y SMTP; buena DX; webhooks de entrega/rebote; sin IP dedicada en gratis | ~90 usuarios por el tope diario; ~270 por el mensual |
| **Amazon SES** | Sin gratis fiable: fuentes contradictorias (3000/mes 12 meses; 62 000/mes si se envía desde EC2; 200 USD de crédito) [V, secundaria, en conflicto] | **0.10 USD/1000** a la carta; desde 21-jul-2026 las cuentas nuevas arrancan en "Essentials" 0.16 USD/1000 y se puede cambiar a la carta [V, secundaria]; IP dedicada 24.95 USD/mes | Muy escalable y barato; requiere **salir del sandbox** (solicitud con caso de uso) [C]; reputación compartida buena si se cuida; más configuración (IAM, SNS para rebotes) | Prácticamente ilimitado: 1000 usuarios ≈ 11 000 correos ≈ 1.1-1.8 USD/mes |
| **Brevo** | **300/día** (≈9000/mes), con pie "Brevo" en el plan gratis; transaccional y marketing comparten volumen [V, secundaria: varios] | 9 USD = 5000/mes (según blog de Brevo) [V, secundaria] | SMTP y API; plataforma de marketing integrada (útil para anuncios con consentimiento) | ~800 usuarios mensual; sin problema de picos |
| **Postmark** | 100/mes [V, secundaria] | 15 USD = 10 000/mes; 1.80 USD extra/1000 [V, secundaria] | **Reputación y velocidad de entrega de referencia** para transaccional; separa flujos transaccional/difusión | Gratis: ~9 usuarios; de pago: ~900 |
| **Mailgun** | 100/día [V, secundaria] | ~15 USD = 10 000/mes | Maduro; plan gratis limitado a 1 dominio y 1 día de logs | ~90 |
| **MailerSend** | 500/mes (otra fuente solo dice "limitado") [V, secundaria, en conflicto] | Starter ~35 USD = 50 000 [V, secundaria] | Cómodo; plantillas | ~45 |
| **SMTP2GO** | 1000/mes, tope diario de 200 (otra fuente: 25/hora) [V, secundaria, en conflicto] | ~15 USD = 10 000 | Buena para SMTP "plug-in"; fiable | ~90 |
| SendGrid | **Retirado**: el plan gratis terminó en mayo 2025 [V, secundaria] | | | Descartar |

Requisitos DNS con dominio propio (comunes a todos) [C, estándar]:
- **SPF**: `v=spf1 include:<proveedor> -all` en el subdominio de envío (si también va Purelymail en la raíz, el subdominio de la app evita choques con el límite de 10 consultas DNS del SPF).
- **DKIM**: 1-3 registros CNAME o TXT que da el proveedor; imprescindible para entregabilidad.
- **DMARC**: `_dmarc.<dominio>` con `p=none` al principio, `rua=` a un buzón de lectura; pasar a `quarantine` cuando SPF y DKIM alineen. Gmail y Yahoo exigen SPF, DKIM y DMARC a emisores de volumen [C].
- Un registro de "return-path"/MAIL FROM propio mejora la alineación (SES y Postmark lo piden o recomiendan).
- Cabecera `List-Unsubscribe` en anuncios; los códigos A2F y verificaciones no la necesitan.

### 4.3 Volumen real de correos

Flujo **decidido** (README, 06 AUT-09): contraseña + código de 8 dígitos por correo en **cada** login, para todos los usuarios (el admin entra por el mismo formulario y añade su factor extra en el mismo campo, ADM-05), sin "recordar dispositivo" en el MVP. Solo se envía correo si la contraseña es correcta (un intento con contraseña errónea no envía nada). Supuestos [E] por usuario activo y mes; la duración de sesión **quedó decidida** como la de 06 AUT-03 (usuarios: **14 días absolutos y 24 h de inactividad**; admin: 8 h y 60 min, ADM-09; 05 §3.3 ya la recoge): con 24 h de inactividad casi cada día de uso exige un login nuevo, así que **el escenario estricto (~15 códigos por usuario/mes, ~20 correos en total) es el valor de planificación**. El escenario base (sesión de 30 días / 7 de inactividad, ~11 correos) se conserva solo como cota inferior de referencia, ya descartada. Los admins (1-3 personas, 1-3 logins al día) añaden < 100 correos/mes en total, despreciable:

| Tipo | Por usuario/mes | Notas |
|---|---|---|
| Código de acceso por inicio de sesión (todos, incluye reenvíos y errores de tecleo, x1.25) | Base: 4-8 (1-2 dispositivos). Estricto: ~15 (~12 días de uso, 1.5 dispositivos) | **El mayor volumen y el más crítico**. No baja con TOTP: el factor voluntario (AUT-13, Post) se suma al código, no lo sustituye |
| Verificación de registro (con reenvíos) | 1.5 (única vez) | Pico en altas |
| Recuperación de contraseña | 0.1-0.2 | |
| Avisos de cuota/vencimiento de video | 1-3 (agrupados semanalmente) | Evitable con banner |
| "Video listo" (opcional) | 0-8 | Desactivado por defecto |
| Anuncios | 1 | Mejor en la app; correo solo opt-in |
| **Avisos de cambios legales** (doc 09 §14) | **~0.5** (promedio anual; 1-2 cambios sustanciales/año x 2 correos [aviso + recordatorio] + 2 menores x 1 correo = ~6/año) | **Ráfaga**: un cambio = 1 correo a **todos** los usuarios activos en pocos días; es el pico que importa, no el promedio |
| **Total (sin "video listo")** | **Planificación: ~20 (escenario estricto, sesión de 14 d / 24 h). Referencia descartada (sesión larga): ~8-12 (11)** | |

Cobertura de cada plan [E; usuarios = tope / correos por usuario; diario con pico de 3x el promedio: promedio 0.37/usuario/día en base y 0.67 en estricto]:

| Plan | Tope | Base (11/mes): por tope mensual | Base: por tope diario | Estricto (20/mes): por tope mensual | Estricto: por tope diario |
|---|---|---|---|---|---|
| Resend gratis | 3000/mes, 100/día | ~270 | **~90** | ~150 | **~50** |
| Brevo gratis | 300/día (≈9000/mes) | ~800 | ~270 | ~450 | ~150 |
| **Resend + Brevo (primario + respaldo)** | 400/día (≈360 efectivos con margen del 10 %) | ~980 | **~320** | ~540 | **~180** |
| Mailgun gratis | 100/día | ~270 | ~90 | ~150 | ~50 |
| SMTP2GO gratis | 1000/mes, 200/día | ~90 | ~180 | ~50 | ~100 |
| MailerSend gratis | 500/mes | ~45 | n/d | ~25 | n/d |
| Postmark gratis | 100/mes | ~9 | n/d | ~5 | n/d |
| Purelymail | 3000/día | n/a (prohibido para anuncios) | ~2700 en teoría | n/a | ~1500 en teoría |
| SES a la carta | sin tope práctico | miles | miles | miles | miles |

**Con el flujo decidido (código en cada login)**: Resend solo cubre ~50-90 usuarios activos por su tope diario; con Brevo de respaldo (que además absorbe el exceso de un día de pico, no solo las caídas) se cubren ~180 con la sesión decidida (~320 solo con sesión larga). El límite que manda es el **diario**, no el mensual. Como el código es la única prioridad innegociable (`a2f` = 0, 40 % reservado, hasta el 100 %), en el escenario estricto el código de acceso por sí solo ocupa ~75 % del tráfico: los avisos y anuncios se recortan antes que los códigos. Con la sesión decidida (14 d / 24 h) aplica la columna estricta: por encima de ~180 usuarios activos pasar a SES primario (~320 solo si la sesión fuera larga) (0.10 USD/1000: 1000 usuarios x 20 = ~20 000 correos ≈ 2-3 USD/mes).

**Avisos de cambios legales (política de doc 09 §14): volumen y presupuesto.** El promedio mensual es despreciable (~0.5 correo/usuario/mes), pero **comparte el tope diario** de Resend/Brevo, así que se programa como una campaña con presupuesto, no como un envío masivo:

| Regla | Valor |
|---|---|
| Tipo y prioridad | `aviso_legal`, prioridad **3** (como `anuncio`); sube a 2 si faltan < 7 días para la entrada en vigor del cambio |
| Presupuesto diario | Reserva 0 %, **máximo 30 %** del tope diario efectivo y solo del sobrante: nunca desplaza a `a2f` (reserva 40 %) ni a verificación/recuperación (30 %) |
| Lotes | Goteo de ~20/hora; el trabajo reanuda al día siguiente si agota el presupuesto; reintentos con el backoff de §4.4 y caducidad de 7 días |
| Plazo | El plazo de aviso (15/30 días, doc 09 §14.3) **empieza por usuario al enviarse** su correo; la fecha global incluye 7 días de holgura para la campaña |
| Reintentos y rebotes | Un rebote (`aviso_rebotado`) no cuenta como aviso por correo; el banner de la app sigue siendo el canal de respaldo |

Duración de una campaña (30 % del tope diario, descontando el uso normal) [E]:

| Plan | Cupo diario de avisos | 20 usuarios | 100 usuarios | 300 usuarios | 1000 usuarios |
|---|---|---|---|---|---|
| Resend gratis (100/día) | ~30 | 1 día | 4 días | 10 días (casi la holgura completa) | No viable: pasar a SES |
| Resend + Brevo (400/día, ~360 efectivos) | ~108 | 1 día | 1 día | 3 días | 10 días |
| SES a la carta | sin tope práctico | horas | horas | horas | horas (~0.10 USD por 1000) |

Con recordatorio en un cambio sustancial, el pico se duplica (aviso + recordatorio). Un cambio sustancial grande a >300 usuarios con Resend gratis ya justifica el paso a SES (§4.5). Si hay cambios menores y sustanciales cercanos, se **agrupan en un solo aviso** para no gastar presupuesto ni fatigar al usuario.

Para la **beta de 20 usuarios**: ~400 correos/mes (~13/día) con la sesión decidida (la cota de sesión larga sería ~220, ~7/día): cualquier plan gratis sobra. Peligros reales: (a) una **difusión de anuncio o de aviso legal a 20-100 usuarios en un día** (agota 100/día de Resend; por eso el aviso legal va con presupuesto y en goteo), (b) un pico de altas, (c) un ataque que pida códigos de login para muchas cuentas (mitigar con rate limit por cuenta e IP de 06).

### 4.4 Diseño resiliente (puerto `Mailer`)

Principio: **un fallo de correo nunca debe impedir el uso del servicio por completo ni perder correos críticos en silencio.**

**Confirmación para el flujo decidido**: el diseño de abajo lo soporta sin cambios de fondo. Las piezas que lo hacen posible son (a) la prioridad `a2f` = 0 con reserva del 40 % y caducidad de 10 min (igual que AUT-09), (b) el circuito abierto con conmutación al respaldo **en el mismo intento** (el código ya generado se reenvía por el segundo proveedor sin emitir otro), (c) la cola *outbox* en la misma transacción que el desafío de login y la clave de idempotencia (sin duplicados), y (d) el contador diario por proveedor con margen del 10 %. Ajustes que exige el flujo: el código **no** puede degradarse a TOTP (06 AUT-13/COR-07: falla cerrado), los dos proveedores deben tener dominio verificado (SPF/DKIM/DMARC) y estar "calentados" **antes** del lanzamiento para que la conmutación no mande los códigos a spam, y la alerta de "edad de un A2F en cola > 60 s" pasa a ser crítica. Detalle de implementación del puerto: doc 04 §5.2.

**Puerto** (`ferimenty-ports`):

```rust
trait Mailer {
    async fn enviar(&self, msg: Correo) -> Result<Entrega, MailError>;  // MailError: Transitorio | CuotaAgotada | Permanente
    fn capacidad(&self) -> Capacidad { dia_restante, mes_restante }       // consulta de cuota propia
}
```

Adaptadores: `resend`, `brevo`/`ses`, `smtp` (genérico, `lettre`, usado para Purelymail o pruebas), `log`, `memory`. El adaptador traduce códigos de respuesta (HTTP 429/403 con "daily limit", 5xx, SMTP 4xx/5xx) en `MailError`.

**Composición** (`ferimenty-app`, decorador `MailerConPrimarioYRespaldo`):
1. Intentar con el proveedor primario si su `circuito` está cerrado.
2. En `CuotaAgotada`, 429 o 3 errores transitorios seguidos: **abrir el circuito** del primario (cooldown hasta medianoche UTC en cuota, 5 min en transitorio) y conmutar al respaldo en el mismo intento.
3. Los errores `Permanente` (buzón inexistente, dominio rechazado) no cambian de proveedor: se registran y suprimen la dirección.
4. Un `ContadorProveedor` en Mongo (`correos_cuota`: `proveedor`, `dia`, `enviados`, `limite`) se actualiza con `$inc` atómico; el límite se configura por proveedor (`ajustes`), con margen de seguridad del 10 %.

**Cola de correos** (reutiliza `trabajos` con `queue = "mail"`, o colección `correos_pendientes`; el correo se encola en la **misma transacción** que el evento de negocio, patrón *outbox* de 05 §6):

| Campo | Uso |
|---|---|
| `tipo` y `prioridad` | `a2f`=0, `verificacion`=1, `recuperacion`=1, `aviso`=2, `anuncio`=3, **`aviso_legal`=3** (sube a 2 si faltan < 7 días para la entrada en vigor) |
| `usuario_id`, `plantilla`, `datos` | La dirección se resuelve al enviar (05 §10); no se copia a logs |
| `intentos`, `proximo_intento`, `expira_en` | Backoff exponencial con jitter: 5 s, 30 s, 2 min, 10 min, 1 h; `a2f` caduca a los 10 min (no tiene sentido reenviar un código vencido), `verificacion` a 24 h, `aviso` 3 días, `anuncio` 7 días, `aviso_legal` 7 días (el siguiente intento lo repone el planificador de la campaña) |
| `idempotency_key` | Evita duplicados por reintento |

**Presupuesto diario por tipo** (porcentaje del tope diario efectivo del proveedor activo; el sobrante de arriba puede usarse por abajo, nunca al revés):

| Tipo | Reserva garantizada | Máximo |
|---|---|---|
| A2F | 40 % (nunca se bloquea por otros tipos) | 100 % |
| Verificación y recuperación | 30 % | 100 % |
| Avisos | 15 % | 30 % |
| Anuncios | 0 % | 15 % y solo si queda holgura; se emiten **en goteo** (p. ej. 20/hora) |
| **Avisos legales** (`aviso_legal`) | 0 % | **30 %** del sobrante, en goteo (~20/hora) y lotes escalonados; comparten el sobrante con los anuncios (el aviso legal tiene preferencia sobre un anuncio) |

Con 100/día de Resend: 40 A2F, 30 verificaciones, hasta 15 avisos, anuncios solo del sobrante. Un anuncio a muchos usuarios se difunde en varios días, o mejor **solo dentro de la app** (banner, colección `anuncios` de 05 §3.14) con correo opt-in.

**Métricas y alertas** (Prometheus, 04 §10): `mail_enviados_total{proveedor,tipo}`, `mail_cuota_restante{proveedor}`, `mail_cola_profundidad{tipo}`, `mail_edad_maxima_seg{tipo}`, `mail_fallos_total{proveedor,codigo}`, `mail_conmutaciones_total`. Alertas: cuota > 70 % (aviso), > 90 % (crítico), primario en circuito abierto, edad de un A2F en cola > 60 s, tasa de rebote > 2 %, quejas > 0.1 % [C: umbrales habituales de la industria]. Una página de administración muestra el consumo y permite pausar anuncios.

**Degradación elegante**:
1. **Sin sustituto del código por correo**: si el correo está caído o sin cuota en **todos** los proveedores, el login **falla cerrado** (06 COR-07) con un mensaje claro; no se degrada a TOTP ni a otro método. El punto único de fallo se mitiga con dos proveedores independientes, reserva de cuota para códigos y alertas, no con un camino de acceso más débil. (El factor TOTP voluntario, AUT-13, es Post y se suma al código; no lo reemplaza.)
2. **Códigos de recuperación** de un solo uso: solo si se activa el factor voluntario (AUT-13, Post).
3. **Verificación de registro** con cola y mensaje "tardará unos minutos"; el enlace y el código se pueden reenviar con límite de 1 cada 60 s por dirección.
4. Si todos los proveedores fallan: banner "problemas con el correo", el A2F por correo se bloquea con mensaje claro, los avisos pasan a banner, los anuncios se descartan; el administrador recibe alerta por canal alterno (notificación push/Telegram/otro, fuera del correo). **Abierto**: el admin tampoco puede iniciar sesión sin el código por correo (ADM-05 añade TOTP, no lo reemplaza); definir un procedimiento de emergencia fuera de banda (p. ej. acceso por SSH al VPS con herramienta de línea de comandos de la app) en 06.
5. **Modo de pruebas** (`log`/`memory`) imprescindible en desarrollo: nunca enviar correos reales desde CI.

### 4.5 Recomendación final de correo

| Rol | Proveedor | Por qué |
|---|---|---|
| **Primario (beta)** | **Resend gratis** (3000/mes, 100/día) con subdominio propio, SPF + DKIM + DMARC `p=none` | Verificado oficial; API sencilla; webhooks; sobra para 20-90 usuarios |
| **Respaldo** | **Brevo gratis (300/día)** — o **Amazon SES** si se acepta el trámite del sandbox y la mayor configuración | Cuota diaria 3x mayor, independiente del primario, 0 EUR; SES es el destino de crecimiento (0.10 USD/1000) |
| Crecimiento (>90 usuarios o 100/día insuficientes) | **Amazon SES** primario + Postmark (15 USD/10k) si la entregabilidad lo exige; o Resend Pro 20 USD | Costos de 1-20 USD/mes |
| **Purelymail** | Solo buzones del dueño. Opcional: tercer respaldo para A2F **con autorización escrita** | Términos ambiguos para automatización, prohíbe anuncios, riesgo de perder los buzones |
| Activar desde el día 1 | **Factor extra del admin (TOTP, ADM-05) en el mismo campo del paso 2**; para usuarios, factor voluntario solo en Post (AUT-13) | No reduce el volumen de correo: el código por correo sigue siendo obligatorio para todos |

Login **decidido** (README): contraseña + código por correo para todos; el volumen resultante está en §4.3. Duración de sesión **cerrada** (14 d absolutos / 24 h de inactividad para usuarios, 06 AUT-03): ~15 códigos por usuario/mes, ~20 correos en total (§4.3); falta solo que el dueño la confirme.

---

## 5. Pendientes y siguientes pasos

1. Ejecutar `08` en 2-3 VPS candidatos (mínimo 60 min sostenidos con steal y disco) y fijar `D`, `R` real y videos/hora; sustituir los [E] de este documento.
2. Medir tamaños reales de PNG/audio/MP4 en 10 proyectos y ajustar la tabla 2.4.
3. Absorber en 05 la cuota de almacenamiento en `usuarios.almacenamiento`, el estado `archivado` de proyectos, el cambio de retención de PNG de versiones (3) y la colección de correo `correos_pendientes`/`correos_cuota`; absorber en 04 los puertos `StorageQuota`, `DiskProbe` y el decorador de `Mailer` (lo hace el otro agente o el dueño: este documento no edita 03/04/05/06).
4. Confirmar en las páginas oficiales los precios de Hetzner, Contabo, Netcup, Hostinger, Brevo, SES, Postmark, Mailgun, MailerSend y SMTP2GO antes de contratar.
5. Escribir a soporte de Purelymail solo si se quiere usarlo como respaldo de A2F.
6. Decidir domicilio fiscal (IVA), precios de planes y pasarela de pago (afecta `f`).

## Fuentes consultadas (2026-11-17)

- Hetzner: [AgentDeals (ajustes abril/junio 2026)](https://agentdeals.dev/hetzner-pricing-2026), [EUCloudCost](https://www.eucloudcost.com/providers/hetzner/), [Better Stack](https://betterstack.com/community/guides/web-servers/hetzner-cloud-review/), [Northflank](https://northflank.com/blog/hetzner-cloud-server-price-increases), [bestusavps (tráfico)](https://bestusavps.com/benchmarks/hetzner/), [puerto 25](https://queensmtp.com/smtp-settings/hetzner), [steal en Hetzner (LowEndTalk)](https://lowendtalk.com/discussion/200758/has-hetzner-disabled-cpu-steal-time-reporting/p2)
- Contabo: [learnwithhasan](https://learnwithhasan.com/vps-providers/contabo-vps/), [onedollarvps](https://onedollarvps.com/pricing/contabo-pricing). OVH: [blog oficial de precios](https://blog.ovhcloud.com/en/posts/pricing-evolution-of-public-cloud-bare-metal-and-vps-at-ovhcloud/), [vpsledger](https://vpsledger.com/providers/ovhcloud/). Netcup: [netcupvoucher G12.5](https://netcupvoucher.com/blog/netcup-g12-5-price-increase-2026), [vpsbenchmarks RS 2000 G12](https://www.vpsbenchmarks.com/hosters/netcup/plans/rs-2000-g12). Hostinger: [hostingdive](https://hostingdive.com/hostinger-vps-real-cost/), [devversus](https://devversus.com/pricing/hostinger-vps). DigitalOcean: [hostingdive](https://hostingdive.com/digitalocean-real-cost/)
- Purelymail: [FAQ](https://purelymail.com/docs/faq), [Términos de servicio](https://purelymail.com/termsofservice). Resend: [precios oficiales](https://resend.com/pricing). SES: [costgoat](https://costgoat.com/pricing/amazon-ses), [superdupr](https://superdupr.com/blog/amazon-ses-pricing). Comparativas de correo transaccional: [Brevo](https://www.brevo.com/blog/best-transactional-email-services/), [SMTP2GO](https://www.smtp2go.com/blog/best-transactional-email-services/), [stackhyre](https://stackhyre.com/transactional-email-pricing/), [metabox](https://metabox.io/free-transactional-email-services/)
