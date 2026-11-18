Crea el proyecto con create_project. Elige aspecto y preset con el usuario y conserva project_id.
1. Lee E1 y schemas/script. Escribe el guion con write_script. Corrige el informe. Lee read_script y pide la revisión del usuario antes de approve_script.
2. Lee E2 y schemas/beats. Divide la narración aprobada en beats consecutivos sin alterar el texto. Usa define_beats y lee list_scenes para obtener cada scene_id.
3. Lanza generate_voice. Consulta get_job hasta succeeded. Lee E3 y schemas/scene. Para cada escena, elige una plantilla, lee su ficha y un ejemplo válido. Envía submit_scene_spec con level=full.
4. Si recibes isError, revisa code, path, hint y fix. Ajusta la spec y vuelve a enviarla con la versión vigente del proyecto. Si no converge tras tres intentos, usa regenerate_scene con mode=template.
5. Comprueba que todos los PNG estén listos. Usa get_scene_preview para revisar el encuadre. Invoca assemble_video, consulta get_job y lee el recurso video. Revisa E7 antes de exportar.
