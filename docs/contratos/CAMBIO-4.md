# CAMBIO-4. Modo de guion por proyecto

El contrato v4 añade `ProjectSettings.modo_guion` con valores `fast` y `thinking`. Serde asigna `fast` a los proyectos SQLite anteriores y a las peticiones que omiten el campo. El esquema de SQLite se conserva. El modo aplica al generar o reescribir un guion con Ferimenty y se guarda como ajuste del proyecto.

| Entrada | Selección |
|---|---|
| Front | Nuevo proyecto → Ajustes avanzados → Modo del guion |
| CLI | `ferimenty run --script-mode thinking` |
| HTTP | `ajustes.modo_guion` en `POST /api/proyectos`, dentro del objeto de ajustes |
| MCP | `script_mode: "thinking"` en `create_project`, para usar con `run_stage` o `run_all` |

El presupuesto es por petición al escritor o al crítico y viene de `[llm].thinking_budget_tokens` (2048 por defecto en el adaptador y en `dev-mac`). La segmentación y las escenas siguen usando instruct. La selección no afecta al guion aportado mediante `write_script`.

Si se agota el presupuesto, el adaptador Ollama continúa con el mismo modelo y el razonamiento parcial para obtener la respuesta final. Ferimenty guarda la respuesta y emite el aviso `thinking_budget_reached`. Los proyectos, los eventos y los resultados de trabajos conservan el texto final y el diagnóstico sin el razonamiento bruto. Si el perfil no tiene modelo de razonamiento o presupuesto positivo, la etapa devuelve `TOOL_MISSING` al pedir `thinking`.

## Perfiles

- **Mac M1.** `dev-mac` declara el modelo instruct y `qwen3:4b-thinking-2507-q4_K_M`, con 2048 tokens de razonamiento y un solo proceso pesado a la vez. Con el modelo instalado, el comando de comprobación funcional es:

  ```sh
  ferimenty run --profile dev-mac --script-mode thinking --seconds 60 --nodes 12 \
    --prompt "Una exploradora encuentra una brújula de recuerdos" --force-approve
  ```

- **Fake y media.** El LLM fake acepta ambos modos para comprobar la selección y los casos de uso. Simula la salida sin ejecutar un modelo.
- **Docker/VPS.** Se conserva el diseño de despliegue con servicios tras TLS. Este cambio reutiliza el adaptador Ollama del núcleo. Un perfil Docker que lo use debe configurar su endpoint y modelo de razonamiento. La implementación equivalente para el despliegue propuesto con llama.cpp queda pendiente. [Arquitectura de despliegue](../04-arquitectura.md).

## Comprobaciones

- Compatibilidad de ajustes guardados sin `modo_guion` en `ferimenty-domain`.
- `project_mode_limits_thinking_to_writer_and_critic` verifica el flujo con el perfil rápido y con razonamiento por proyecto, y el uso de instruct para segmentación y escenas.
- `crates/ferimenty/tests/script_mode.rs` compone SQLite, archivo y el adaptador Ollama con un servidor simulado. Comprueba el presupuesto del perfil, la segunda petición al mismo modelo con el parcial y la ausencia del razonamiento en proyecto, trabajo y eventos.
- El binario fake v4 se verificó por la CLI y el servidor. La CLI ensambló con el modo elegido. Las altas HTTP omitida y explícita guardaron `fast` y `thinking` respectivamente. El alta MCP guardó `thinking` en el mismo agregado consultado por HTTP. El smoke del front real confirmó el valor predeterminado a las tres anchuras.
- La etapa de guion real por HTTP en Mac usó `dev-mac` con un presupuesto temporal de 64 y una sola iteración. Qwen3-4B Thinking produjo un guion de 150 palabras con score 9.0 en 89.6 s. Los dos avisos de presupuesto correspondieron al escritor y al crítico. El trabajo terminó en `succeeded`, el proyecto quedó en `GUION_GENERADO` y Ollama descargó el modelo. La comprobación de identidad del modelo en ambas peticiones se realizó contra Ollama simulado.
