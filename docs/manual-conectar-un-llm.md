# Conectar un modelo de lenguaje a Ferimenty

Ferimenty necesita un modelo de lenguaje (LLM) para escribir el guion y dirigir cada escena. Esta guía es para quien no ha instalado ninguno. Todo se hace en **Configuración › Conexiones locales**.

## 1. Elige dónde corre el modelo
| Opción | Cuándo conviene | Qué instalar |
|---|---|---|
| **Ollama** (recomendada) | Lo más simple. Funciona con GPU, aunque sea antigua, y con CPU. | ollama.com, un instalador |
| **LM Studio** | Prefieres una ventana para elegir modelos. | lmstudio.ai, activar «Local Server» |
| **llama.cpp, Jan, vLLM, KoboldCpp** | Ya lo tienes o buscas control fino. | Su propio instalador |
| **IA externa** (MCP, CLI o clave de API) | Tu equipo es muy limitado o quieres más calidad. | Ver «IA externa» |

## 2. Qué modelo te conviene
Pulsa **Analizar mi equipo**. Ferimenty lee tu memoria, tu GPU y tu CPU y te propone un modelo concreto. Como guía:
- **8 GB de RAM sin GPU:** un modelo de 3 a 4 mil millones de parámetros (Qwen3-4B o Llama 3.2-3B). Funciona, pero más lento y con dibujos más simples.
- **16 GB o más, o una GPU:** un modelo de 7 a 8 mil millones.
- Con poca memoria, cierra otros programas pesados mientras se genera el vídeo.

## 3. Conectarlo
1. Instala y abre el programa elegido. En Ollama, descarga el modelo con `ollama pull <nombre>`.
2. En **Conexiones locales** pulsa **Buscar**: Ferimenty prueba los puertos habituales (Ollama 11434, LM Studio 1234, llama.cpp 8080, Jan 1337, vLLM 8000, KoboldCpp 5001) y lista lo que encuentra.
3. Elige la conexión y el modelo de la lista. Si no aparece, escribe la dirección a mano (por ejemplo `http://127.0.0.1:11434`).
4. Pulsa **Probar**. Debe salir «Conectado» y el nombre del modelo.

## 4. Si algo falla
- **No encuentra nada:** el programa no está abierto, o escucha en otro puerto. Ábrelo y pulsa Buscar otra vez.
- **Conecta pero tarda mucho:** el modelo es demasiado grande para tu equipo. Prueba uno más pequeño.
- **Respuestas vacías o cortadas:** cierra otros programas; si sigue, cambia de modelo.

## 5. IA externa (opcional)
Se usa solo si tú lo eliges al crear el proyecto, y la vista previa te dice qué parte va fuera.
- **MCP:** Claude Desktop, Claude Code o Codex se conectan a Ferimenty.
- **CLI:** usa la herramienta de tu suscripción. **Es tu responsabilidad comprobar que los términos de tu suscripción permiten este uso.**
- **Clave de API:** pegas tu clave; se guarda en tu equipo y se paga por uso.
Los textos de tu proyecto se envían a ese tercero: hay que aceptarlo expresamente.
