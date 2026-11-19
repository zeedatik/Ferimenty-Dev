## qwen (qwen3:4b-instruct-2507-q4_K_M)  inicio=2026-11-18 07:58:40  baseline={'free_pct': 68, 'swap_used_mb': 3112.75, 'pressure_level': 1}  carga_s=None
- escenas n=14: JSON 1er intento 14/14; spec válida 1er intento (con autofix, como el pipeline) 11/14; sin autofix 11/14; válida en ≤2 intentos 14/14
  dominio (n=14 specs válidas): título≤7 14/14, título≤5 13/14, plantilla correcta 14/14, fase correcta 14/14, est_duration copiada 14/14, título copia la narración 2/14
- correcciones n=3: corregida en 1er intento 2/3; en ≤2 2/3; cambios colaterales [['est_duration', 'template', 'title', 'cast', 'framing'], ['est_duration', 'phase', 'cast', 'framing'], None]
- segmentación n=3: JSON 1/3; válida 1er intento 0/3; ≤2 1/3; [({'n_nodos': 6, 'cobertura': 1.42, 'tipos_distintos': 6, 'n_personajes': 3}, ['cobertura 1.42 fuera de 0.85-1.15']), ({}, ['JSON inválido']), ({}, ['JSON inválido'])]
- guiones n=2: [('guion1', 297, False, False, False), ('guion2', 280, False, False, False)]; crítico JSON/esquema/consistente 2/2/2/2; scores propios [8, 8]; guion malo -> [4]
- llamadas n=32: gen tok/s mediana 13.8; prompt tok/s mediana 458.2; TTFT mediana 5.5 s; razonamiento tokens mediana 0.0 (máx 0); truncadas 2
- tiempo total por tarea (mediana s): scene 18.8 (n=14), fix 40.0 (n=3), seg 85.4 (n=3), script 61.7 (n=2)
- memoria: {'peak_rss_mb': 2696.640625, 'min_free_pct': 13, 'max_swap_mb': 3868.75, 'max_pressure_level': 2}

## twil-nothink (TwIL-8B.i1-IQ4_XS.gguf)  inicio=2026-11-18 08:13:18  baseline={'free_pct': 63, 'swap_used_mb': 2818.25, 'pressure_level': 1}  carga_s=8.94435715675354
- escenas n=14: JSON 1er intento 14/14; spec válida 1er intento (con autofix, como el pipeline) 8/14; sin autofix 7/14; válida en ≤2 intentos 11/14
  dominio (n=11 specs válidas): título≤7 11/11, título≤5 11/11, plantilla correcta 11/11, fase correcta 11/11, est_duration copiada 11/11, título copia la narración 2/11
- correcciones n=3: corregida en 1er intento 3/3; en ≤2 3/3; cambios colaterales [['est_duration', 'template', 'cast', 'framing'], ['est_duration', 'phase', 'cast', 'framing', 'camera'], ['est_duration', 'bg', 'title', 'cast', 'framing']]
- segmentación n=3: JSON 3/3; válida 1er intento 1/3; ≤2 1/3; [({'n_nodos': 6, 'cobertura': 1.42, 'tipos_distintos': 5, 'n_personajes': 3}, ['el último no es cta', 'cobertura 1.42 fuera de 0.85-1.15']), ({'n_nodos': 5, 'cobertura': 1.0, 'tipos_distintos': 4, 'n_personajes': 2}, ['nodo 2: concepto > 8 palabras', 'nodo 3: concepto > 8 palabras']), ({'n_nodos': 6, 'cobertura': 1.0, 'tipos_distintos': 5, 'n_personajes': 1}, [])]
- guiones n=2: [('guion1', 293, False, False, False), ('guion2', 264, False, False, False)]; crítico JSON/esquema/consistente 2/2/2/2; scores propios [7, 6]; guion malo -> [4]
- llamadas n=33: gen tok/s mediana 4.7; prompt tok/s mediana 39.3; TTFT mediana 23.0 s; razonamiento tokens mediana 0 (máx 0); truncadas 2
- tiempo total por tarea (mediana s): scene 86.8 (n=14), fix 124.5 (n=3), seg 284.0 (n=3), script 205.9 (n=2)
- memoria: {'peak_rss_mb': 441.921875, 'min_free_pct': 3, 'max_swap_mb': 5380.12, 'max_pressure_level': 2}

## twil-think (TwIL-8B.i1-IQ4_XS.gguf)  inicio=2026-11-18 21:17:47  baseline={'free_pct': 44, 'swap_used_mb': 1542.56, 'pressure_level': 1}  carga_s=20.068881034851074
- escenas n=6: JSON 1er intento 6/6; spec válida 1er intento (con autofix, como el pipeline) 6/6; sin autofix 6/6; válida en ≤2 intentos 6/6
  dominio (n=6 specs válidas): título≤7 6/6, título≤5 6/6, plantilla correcta 6/6, fase correcta 6/6, est_duration copiada 6/6, título copia la narración 0/6
- correcciones n=0: corregida en 1er intento -; en ≤2 -; cambios colaterales []
- segmentación n=0: JSON -; válida 1er intento -; ≤2 -; []
- llamadas n=6: gen tok/s mediana 6.9; prompt tok/s mediana 66.1; TTFT mediana 13.6 s; razonamiento tokens mediana 582.0 (máx 587); truncadas 0
- tiempo total por tarea (mediana s): scene 146.2 (n=6)
- memoria: {'peak_rss_mb': 366.65625, 'min_free_pct': 3, 'max_swap_mb': 4034.25, 'max_pressure_level': 2}

## twil-think (TwIL-8B.i1-IQ4_XS.gguf)  inicio=2026-11-18 21:33:55  baseline={'free_pct': 63, 'swap_used_mb': 2172.38, 'pressure_level': 1}  carga_s=52.03618001937866
- escenas n=0: JSON 1er intento -; spec válida 1er intento (con autofix, como el pipeline) -; sin autofix -; válida en ≤2 intentos -
- correcciones n=3: corregida en 1er intento 3/3; en ≤2 3/3; cambios colaterales [['est_duration', 'template', 'cast', 'framing'], ['est_duration', 'phase', 'cast', 'framing', 'camera'], ['est_duration', 'bg', 'title', 'cast', 'framing']]
- segmentación n=0: JSON -; válida 1er intento -; ≤2 -; []
- llamadas n=3: gen tok/s mediana 6.5; prompt tok/s mediana 55.1; TTFT mediana 18.3 s; razonamiento tokens mediana 579 (máx 587); truncadas 0
- tiempo total por tarea (mediana s): fix 182.3 (n=3)
- memoria: {'peak_rss_mb': 366.09375, 'min_free_pct': 4, 'max_swap_mb': 3845.38, 'max_pressure_level': 2}

