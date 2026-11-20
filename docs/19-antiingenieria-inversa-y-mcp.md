# 19 - Antiingeniería inversa, fraude de cuotas y riesgo del MCP (esqueleto)

Estado: ESQUELETO. Lo completa otro agente tras instalar las skills BEA, SkillGuard y Agent Security. Este archivo existe para que el [plan de suscripción, referidos y protección (18)](18-plan-suscripcion-referidos-y-proteccion.md) lo enlace; no contiene decisiones propias.

## Alcance

Este documento desarrollará, sobre el modelo y las decisiones de arquitectura ya fijadas en el doc 18 (§9 «Protección del cliente local y del MCP»):

1. Amenazas contra la app local y el binario: parcheo para saltar cuotas, extracción de activos cifrados (prompts, playbook, plantillas), falsificación de licencias y tickets, repetición (replay), manipulación del reloj, clonación de dispositivo.
2. Riesgo propio del MCP: un cliente externo poco confiable que llama herramientas que gastan cuota (bucles, inyección de prompts, confirmación humana, topes por sesión).
3. Pipeline de build endurecido (tarea C4 del doc 18): símbolos, ofuscación de coste razonable, firmado y notarización, integridad en ejecución, cadena de suministro.
4. Pruebas ofensivas y criterios de aceptación verificables.

## Pendiente

- Pendiente: lo completa otro agente tras instalar las skills BEA/SkillGuard/Agent Security.
- No contradecir el principio del doc 18: el servidor es la autoridad; un binario local no puede ser a prueba de todo. El objetivo es elevar el costo de la piratería frente a un precio de 1-2 USD y mover el valor al servidor.
- Reutilizar y referenciar los controles existentes: LOC-01..LOC-15 del doc 11 §7.2, IPC-* del doc 06 §4.7, SDL del doc 06 §4.16.
