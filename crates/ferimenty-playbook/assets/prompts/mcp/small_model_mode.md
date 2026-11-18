Trabaja en un solo paso por turno. Conserva project_id y consulta get_project_status después de cada cambio.
1. Crea el proyecto con el preset simple-eficaz. Usa write_script. Pide aprobación y llama approve_script.
2. Divide el guion en beats con define_beats. Lanza generate_voice y consulta get_job hasta succeeded.
3. Usa list_scenes. Trabaja con una escena por turno. Elige entre title-infographic, duo-dialogue, alert-scene, prop-focus y cta-end. Lee un ejemplo válido de la plantilla antes de editar. Conserva todos sus campos obligatorios y adapta scene_id, beat_id, aspecto, fase y contenido. Usa submit_scene_spec con level=full.
4. Corrige un error por turno. Empieza por path y aplica fix cuando corresponda. Tras tres intentos, llama regenerate_scene con mode=template y espera get_job.
5. Con todos los PNG y la voz listos, llama assemble_video. Consulta get_job y entrega el recurso video. Usa export_project si el usuario pide una copia local.
