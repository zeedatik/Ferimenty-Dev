# IOP-1 · Verificación independiente de Cloud Contract v1

Este código en Node ejecuta los vectores del contrato frente a una segunda implementación. El servicio Cloud usa Rust. El verificador de Node sirve como prueba de interoperabilidad y carece de integración con HTTP, almacenamiento y llaves operativas.

Desde la raíz, con Node.js 20 o posterior y el toolchain Rust del repositorio:

```sh
node --test services/cloud/test/interop.test.mjs
cargo test --locked -p ferimenty-licensing --test vectors
git diff --exit-code HEAD -- crates/ferimenty-licensing/tests/vectors
```

El test usa los seis archivos de `crates/ferimenty-licensing/tests/vectors/` en solo lectura. Valida la raíz FKS1, los estados del lease FRL1, tickets FTK1 y su ciclo, la prueba FPP1, la lista FRV1 y los escenarios de cuota. FTA1 se comprueba con un recibo auxiliar firmado con una semilla pública de prueba, porque los seis archivos actuales no incluyen un recibo.

Se altera un byte de firma por token. Cuando el token ya tenía otro error de sobre, clave o dispositivo, el test exige conservar la precedencia de ese error. En macOS arm64, Node 26.13.0 y Rust 1.99.1 se cotejaron además 405 resultados originales o mutados con la API pública de Rust. Esa comprobación puntual incluyó carga cambiada, relleno base64url y un segmento adicional. La prueba permanente valida los vectores de Rust en ambos lenguajes y comprueba la regeneración determinista en Rust.

La comprobación Ed25519 de Node añade rechazo explícito para puntos de orden pequeño en la clave y en R, además de R y S fuera de rango. Esto mantiene los casos negativos probados con independencia de la versión de OpenSSL. Se verificaron los vectores y los bordes indicados. El código de prueba no sustituye la validación Rust del servicio ni cubre todas las codificaciones posibles de una clave arbitraria.

La prueba FPP1 recibe un destino literal. La construcción del destino a partir de la petición real, la política de persistencia y las carreras del ledger en Mongo pertenecen a la integración de Cloud. [Contrato y pendientes](../../docs/contratos/CLOUD-C1-PENDIENTES.md)
