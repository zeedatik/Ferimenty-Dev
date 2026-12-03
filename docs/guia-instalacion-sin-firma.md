# Guía de instalación de Ferimenty (app sin firma oficial)

> Para quien va a instalar Ferimenty. Estado al **2026-11-20**: la app **no tiene firma oficial** de Apple ni de Microsoft y, por decisión del dueño (DD-14 del [plan 18](18-plan-suscripcion-referidos-y-proteccion.md)), se distribuye así de forma permanente por ahora. Por eso macOS y Windows mostrarán una advertencia al abrirla. Esta guía explica por qué, cómo comprobar que lo que descargaste es auténtico y cómo instalarla sin desactivar las protecciones de tu equipo.
>
> Marcas: **[VERIFICADO fuente, fecha]** = leído en la fuente indicada ese día. **[PENDIENTE DE PROBAR]** = no se ha probado en una instalación real; no se asegura que funcione. **[POR PUBLICAR]** = la publicación o verificación operativa sigue pendiente. DD-16 fija `ferimenty.com` como dominio objetivo y A0/X7 comprueban el registro y la operación. Los nombres de archivo con `<versión>` son ejemplos; usa los que muestre la página oficial.

## Advertencia de seguridad (léela primero)

**Instala Ferimenty solo si la descargaste del sitio oficial y el hash SHA-256 coincide** (y, mejor, la firma minisign también). Una app sin firma no tiene un firmante que tu sistema pueda comprobar: si alguien te pasa un instalador por otro sitio, chat o correo, **no hay forma de saber que es el original** y podría ser malware. Si el hash no coincide, **no la abras** y avísanos.

**Lo que nunca te pedimos**, y desconfía si alguien te lo pide: desactivar Gatekeeper (`spctl --master-disable`), apagar SmartScreen o el antivirus, excluir carpetas de Defender, ejecutar comandos con `sudo`, ni escribir tu contraseña o datos de pago en la app. **La app nunca pide contraseña ni datos de pago**: la cuenta y el pago son solo en el sitio oficial.

## 1. Qué significa «sin firma»

Las «firmas oficiales» (Apple Developer ID con notarización, y Authenticode en Windows) son un servicio de pago que permite al sistema verificar quién publicó el programa. Ferimenty no las contrata ahora, así que:

- macOS y Windows no pueden verificar al autor y muestran un aviso.
- **Eso no significa que la app sea maliciosa, pero tampoco prueba que sea segura**: solo significa que el sistema no lo puede confirmar.
- En su lugar, Ferimenty publica sus propias comprobaciones: un **SHA-256** y una **firma minisign** con la clave del proyecto. Protegen contra descargas corruptas o alteradas **si las verificas con la clave pública del sitio oficial**.
- **Builds de terceros:** versiones compiladas, empaquetadas o «crackeadas» por otras personas pueden contener código malicioso y no tienen soporte. Solo la descarga del canal oficial es soportada.
- Las actualizaciones también se verifican con una clave propia del proyecto, no con la firma del sistema.

## 2. Descargar solo del canal oficial

1. Escribe tú mismo la dirección del sitio oficial, `https://ferimenty.com` **[POR PUBLICAR]**, o entra desde un marcador que hayas creado tú. No uses enlaces de anuncios, buscadores, redes ni mensajes.
2. Comprueba que la barra del navegador muestre exactamente ese dominio y el candado de HTTPS.
3. Entra en la página de descargas y baja **todos** estos archivos de la misma versión: el instalador (macOS: `.dmg`; Windows: instalador o portable, **[POR PUBLICAR]** el formato definitivo), el archivo del hash (`SHA256SUMS`) y el de la firma (`<archivo>.minisig`).
4. La página «Verificar mi descarga» **[POR PUBLICAR]** repite el SHA-256 de cada archivo y la clave pública. No hay espejos oficiales ni otros sitios de descarga.

## 3. Verificar la descarga

### 3.1 Comprobar el SHA-256

**macOS (Terminal):** `shasum` viene con el sistema **[VERIFICADO prueba local, macOS 26.6.2, 2026-11-20]**.

```sh
cd ~/Downloads
shasum -a 256 Ferimenty-<versión>-macos-arm64.dmg
```

**Windows (PowerShell):** **[PENDIENTE DE PROBAR]** (no se ha probado en Windows; `Get-FileHash` es un comando estándar de PowerShell).

```powershell
cd $env:USERPROFILE\Downloads
Get-FileHash .\Ferimenty-<versión>-windows-x64.exe -Algorithm SHA256
```

Compara el resultado, carácter por carácter, con el publicado en el sitio oficial (mayúsculas o minúsculas da igual). **Si no coincide, borra el archivo y no lo abras.** Una alternativa en Windows es `certutil -hashfile <archivo> SHA256` **[PENDIENTE DE PROBAR]**.

### 3.2 Comprobar la firma minisign (recomendado)

El SHA-256 que se descarga del mismo sitio protege contra archivos dañados; la firma minisign protege además si alguien cambia el archivo **y** su hash, siempre que tengas la **clave pública auténtica**.

**La clave pública** se publica en tres lugares, que deben coincidir: (1) la página «Verificar mi descarga» del sitio oficial, (2) el repositorio del proyecto (archivo `docs/clave-publica-minisign.pub`) y (3) esta guía. Hoy **ninguna está publicada [POR PUBLICAR]**: cuando exista, su texto será una línea que empieza por `RW` y aparecerá aquí:

```
Clave pública minisign de Ferimenty: [POR PUBLICAR]
```

**Instalar minisign**

- macOS: `brew install minisign` **[VERIFICADO prueba local con Homebrew, fórmula `minisign` 0.12, 2026-11-20]**. Sin Homebrew, ver [jedisct1.github.io/minisign](https://jedisct1.github.io/minisign/).
- Windows: descarga el ejecutable desde la página del proyecto minisign (enlace anterior) o instálalo con tu gestor de paquetes. **[PENDIENTE DE PROBAR]**

**Verificar** (sustituye `<CLAVE_PUBLICA>` por la línea `RW...` publicada):

```sh
minisign -Vm Ferimenty-<versión>-macos-arm64.dmg -P <CLAVE_PUBLICA>
```

Debe responder `Signature and comment signature verified`, seguido del comentario firmado (versión y fecha). Cualquier otro mensaje significa **no instalar**. Se espera que `minisign` busque `Ferimenty-<versión>-macos-arm64.dmg.minisig` en la misma carpeta; para otra ruta usa `-x <ruta.minisig>`. En Windows el comando es el mismo con las rutas de PowerShell **[PENDIENTE DE PROBAR]**.

## 4. Instalar en macOS (Apple Silicon, macOS 14 o posterior)

> **Qué esperar.** macOS comprueba las apps descargadas con Gatekeeper. Apple documenta el procedimiento para abrir una app de un desarrollador no identificado o sin notarizar: **intentar abrirla, luego ir a Ajustes del Sistema > Privacidad y seguridad y pulsar «Abrir de todos modos»** [VERIFICADO support.apple.com/102445, página de 2026-05-27; sus capturas son de macOS Sequoia, no menciona macOS 26 Tahoe]. Apple advierte que ejecutar software sin firmar ni notarizar puede exponer tu equipo y datos personales a malware. Los nombres exactos de botones pueden variar según versión e idioma (en Apple: «Open Anyway», en español de México «Abrir de todos modos»).

### 4.1 Pasos

1. **Verifica la descarga** (sección 3).
2. Haz doble clic en el `.dmg`. Se monta y se abre una ventana con el icono de Ferimenty. *(Captura descrita: ventana de Finder con el icono de Ferimenty y una flecha o acceso directo a «Aplicaciones».)*
3. Arrastra **Ferimenty** a la carpeta **Aplicaciones** y expulsa el disco desde la barra lateral de Finder.
4. Abre **Aplicaciones** y haz doble clic en Ferimenty. Verás un diálogo que dice que macOS no puede verificar que la app esté libre de software malicioso (o que «no se puede abrir»). *(Captura descrita: diálogo con el icono de la app, un texto de advertencia y botones «Hecho»/«Mover a la papelera» o equivalente. No hay botón para abrirla aquí.)* Pulsa **Hecho** (no «Mover a la papelera»).
5. Abre el menú  > **Ajustes del Sistema** > **Privacidad y seguridad**.
6. Baja hasta el apartado **Seguridad**. Aparece un texto como «"Ferimenty" se bloqueó para proteger tu Mac» con el botón **Abrir de todos modos**. *(Captura descrita: sección «Seguridad» con ese texto y el botón a la derecha.)* El botón solo aparece **después** de intentar abrir la app; si no lo ves, repite el paso 4 y vuelve a este panel enseguida **[PENDIENTE DE PROBAR]** (fuentes secundarias indican que el botón se muestra durante un tiempo limitado; Apple no da la duración).
7. Pulsa **Abrir de todos modos**; macOS puede pedir tu contraseña o Touch ID **[PENDIENTE DE PROBAR]**.
8. En el nuevo diálogo pulsa **Abrir**. Apple indica que la app queda guardada como excepción y después se abre con doble clic [VERIFICADO support.apple.com/102445, 2026-05-27]. Ferimenty abre el navegador en `http://127.0.0.1:<puerto>`.

### 4.2 Clic derecho > Abrir

Antes de macOS Sequoia (15), clic derecho (o Control-clic) > **Abrir** mostraba un botón para abrir la app. **Desde Sequoia ese atajo se retiró** [secundarias: [MacRumors, 2024-08-06](https://www.macrumors.com/2024/08/06/macos-sequoia-gatekeeper-security-change/) y [AppleInsider, 2024-08-06](https://appleinsider.com/articles/24/08/06/apple-removes-control-click-option-for-skipping-gatekeeper-in-macos-sequoia); la página de Apple 102445 no lo menciona]. En macOS 14 (Sonoma) **puede** seguir sirviendo **[PENDIENTE DE PROBAR]**. En macOS 15 y 26 usa el procedimiento de 4.1. No hemos probado este paso en macOS 26.

### 4.3 Alternativa de Terminal: quitar la marca de cuarentena (más técnico, con riesgo)

Cuando descargas un archivo, el sistema le añade el atributo `com.apple.quarantine`, que activa la comprobación de Gatekeeper. Puedes quitarlo **solo de la app de Ferimenty**, después de verificar el hash:

```sh
xattr -d com.apple.quarantine /Applications/Ferimenty.app
```

- **Funcionamiento del comando [VERIFICADO prueba local, macOS 26.6.2, 2026-11-20]:** `xattr -d com.apple.quarantine` elimina el atributo de un archivo (probado con un archivo de prueba, no con la app). **Que Gatekeeper deje de preguntar tras quitarlo es [PENDIENTE DE PROBAR]** con la app real y en macOS 26; Apple no documenta esta ruta en su página oficial.
- **Riesgo:** quitas la comprobación para esa app sin que macOS revise nada. Úsalo solo si descargaste del sitio oficial y el hash y la firma coincidieron. **No** lo apliques a archivos de otras fuentes ni con `sudo` sobre carpetas enteras (`xattr -dr`, `-c` en `~/Downloads`).
- El procedimiento 4.1 es el recomendado; es el que describe Apple.

### 4.4 Problemas frecuentes en macOS

| Síntoma | Qué hacer |
|---|---|
| «"Ferimenty" está dañado y no se puede abrir. Debes moverlo a la papelera» | Suele ser la cuarentena de una app sin notarizar. Verifica el hash; si coincide, repite 4.1 o usa 4.3. Si el hash **no** coincide, el archivo está alterado: bórralo y descárgalo de nuevo |
| No aparece «Abrir de todos modos» | Intenta abrir la app y entra de inmediato en Privacidad y seguridad; baja hasta «Seguridad». Si el Mac lo administra una empresa, la opción puede estar bloqueada por el administrador |
| «No se puede abrir porque Apple no puede comprobar si contiene software malicioso» y no hay botón | Es el mismo aviso (paso 4); usa Ajustes > Privacidad y seguridad |
| macOS dice que detectó malware y la mandó a la papelera | **No la restaures ni la abras.** Descarga de nuevo y verifica; si se repite, avísanos |
| La app abre pero no genera videos | Comprueba el LLM, el modelo, el navegador y FFmpeg con libass y FFprobe en el `PATH`. En una compilación local puedes indicar el navegador con `FERIMENTY_CHROMIUM`. [Requisitos comprobados en macOS](../deploy/macos/README.md#requisitos-de-ejecución) |
| Pide acceso al Llavero con frecuencia | Puede ocurrir en apps sin firma estable **[PENDIENTE DE PROBAR]**; usa «Permitir» solo para Ferimenty |

## 5. Instalar en Windows

> **No se ha probado en Windows [PENDIENTE DE PROBAR].** La app se desarrolló y probó en macOS; la tarea X6 del plan 18 cubre la portabilidad a Windows y el dueño la probará antes de anunciar soporte. Tómalo como una guía provisional: los pasos describen el comportamiento conocido de Windows y pueden no coincidir con tu versión. No existe todavía un instalador de Windows publicado. **[POR PUBLICAR]**
>
> Fuentes: no se pudo leer la página oficial de soporte de Microsoft sobre SmartScreen en esta sesión (la dirección consultada devolvió 404); los pasos de «Más información > Ejecutar de todas formas» y «Desbloquear» se basan en guías secundarias, como la de la [Universidad de Wisconsin](https://kb.wisc.edu/hd-cps/144696) [secundarias, leídas por extracto de búsqueda el 2026-11-20].

### 5.1 Pasos

1. Descarga del sitio oficial y **verifica el SHA-256** (sección 3). Si el navegador (Edge, Chrome) avisa de que el archivo «no se descarga habitualmente», elige **Conservar** solo si el hash luego coincide.
2. **Desbloquear el archivo (opcional, antes de abrir):** clic derecho en el archivo > **Propiedades**. En la pestaña **General**, abajo, si ves «Este archivo proviene de otro equipo y es posible que se bloquee…», marca **Desbloquear** y pulsa **Aplicar**. *(Captura descrita: cuadro de Propiedades con la casilla «Desbloquear» junto al botón «Aplicar».)* Equivale a quitar la marca de «descargado de Internet».
3. Haz doble clic en el instalador. Aparece una ventana azul: **«Windows protegió su PC»** («Microsoft Defender SmartScreen impidió el inicio de una aplicación no reconocida»). *(Captura descrita: ventana azul con el único botón «No ejecutar» y un enlace «Más información».)*
4. Pulsa **Más información**. Revisa que el nombre del archivo sea el que descargaste (el editor figurará como «Desconocido»: es esperable sin firma).
5. Pulsa **Ejecutar de todas formas**. *(Captura descrita: el mismo diálogo con el botón «Ejecutar de todas formas» junto a «No ejecutar».)*
6. Si aparece el Control de cuentas de usuario, comprueba que muestra el nombre del instalador de Ferimenty y pulsa **Sí**. Si es un portable, extrae el `.zip` a una carpeta propia (por ejemplo, en tu carpeta de usuario) y ejecuta el `.exe` desde allí.

### 5.2 Microsoft Defender y el antivirus

- Un programa nuevo y sin firma puede ser marcado como sospechoso por Defender o por otro antivirus aunque sea legítimo (falso positivo).
- Si Defender **bloquea o pone en cuarentena** el archivo: no lo excluyas de inmediato. Verifica el hash; si no coincide, bórralo. Si coincide, puedes ver los detalles en **Seguridad de Windows > Protección antivirus y contra amenazas > Historial de protección**, y avisarnos del falso positivo.
- **No** apagues SmartScreen ni la protección en tiempo real, y **no** excluyas carpetas completas (por ejemplo, `Descargas`). Si decides permitir **un solo archivo** de forma puntual, hazlo solo después de verificar el hash y reactiva la protección.

### 5.3 Problemas frecuentes en Windows

| Síntoma | Qué hacer |
|---|---|
| Solo veo «No ejecutar» y no hay «Ejecutar de todas formas» | Pulsa primero «Más información». Si no aparece, usa **Desbloquear** (paso 2) y vuelve a abrir. En equipos de empresa o escuela el administrador puede bloquearlo |
| Defender elimina o aísla el archivo | Ver 5.2: verifica el hash antes de cualquier excepción |
| El navegador no deja conservar la descarga | Usa el menú de la descarga > **Conservar**, solo si luego el hash coincide |
| La app abre pero no genera videos | No es un problema de firma. En Windows la compatibilidad aún no se ha probado (tarea X6) |

## 6. Actualizaciones

El publicador genera un manifiesto firmado con la clave de actualizaciones del proyecto. Una futura compilación macOS con el canal configurado comprobará la versión al abrir y desde el menú **Ferimenty › Buscar actualizaciones…**. Cuando confirme que el paquete se descargó y verificó, pulsa **Instalar y reiniciar**. Mientras se publica el canal, descarga y verifica las versiones desde el sitio oficial como indica la sección 3. Windows seguirá usando instalación manual hasta que se publique su actualizador.

## 7. Desinstalar

**macOS:** cierra Ferimenty (menú Ferimenty > detener servidor), arrastra `Ferimenty.app` de **Aplicaciones** a la **Papelera** y vacíala. Tus proyectos, voces y videos se guardan aparte, en `~/Library/Application Support/Ferimenty/`; **bórralos solo si ya no los necesitas** (Finder > Ir > Ir a la carpeta). Para quitar la excepción de seguridad no hace falta nada más.

**Windows:** **[PENDIENTE DE PROBAR]** Con instalador: Configuración > Aplicaciones > Aplicaciones instaladas > Ferimenty > Desinstalar. Con versión portable: cierra la app y borra la carpeta. La carpeta de datos de proyectos en Windows aún no está definida (tarea X6); la guía la indicará.

Para eliminar tu cuenta o tu instalación del servicio, usa el botón «Eliminar mi instalación» de la app o el sitio oficial (plan 18 §7.5).

## 8. Si algo no coincide o parece raro

- **Hash o firma distintos:** no abras el archivo; bórralo, descarga de nuevo desde el sitio oficial y repite la verificación. Si persiste, escríbenos con el nombre del archivo y el hash que obtuviste (contacto: **[POR PUBLICAR]**).
- **Alguien te envió el instalador:** no lo uses; descarga del sitio oficial.
- **Te piden desactivar protecciones, instalar con `sudo` o escribir tu contraseña en la app:** no es nuestro procedimiento. Detente.

## 9. Cuándo cambiará esto

Si la demanda o los ingresos lo justifican, el dueño puede reevaluar contratar la firma oficial (criterio en [plan 18, DD-14](18-plan-suscripcion-referidos-y-proteccion.md#decisiones-del-dueño-2026-11-19)). Si ocurre, esta guía se actualizará y se avisará en el sitio oficial.

## Fuentes (consultadas el 2026-11-20)

- Apple, «Abrir una app de un desarrollador no identificado o sin notarizar» (support.apple.com/102445, versión de 2026-05-27): <https://support.apple.com/en-us/102445>.
- Sequoia retira el Control-clic (secundarias): <https://www.macrumors.com/2024/08/06/macos-sequoia-gatekeeper-security-change/>, <https://appleinsider.com/articles/24/08/06/apple-removes-control-click-option-for-skipping-gatekeeper-in-macos-sequoia>.
- SmartScreen «Más información > Ejecutar de todas formas» y «Desbloquear» (secundaria): <https://kb.wisc.edu/hd-cps/144696>.
- minisign: <https://jedisct1.github.io/minisign/>.
- Pruebas locales del 2026-11-20 en macOS 26.6.2: `shasum`, `xattr -d com.apple.quarantine` sobre un archivo de prueba y `brew info minisign`.
