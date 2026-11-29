# Seguridad remota (v0.3.0)

## Transporte

- HTTPS obligatorio. TLS con validación de certificados; nunca se desactiva.
- Solo se permiten excepciones HTTP para `127.0.0.1`/`localhost` en builds
  de depuración mediante `RICEKIT_TEST_ALLOW_HTTP=1`.
- Se rechazan URLs con credenciales integradas, esquemas no HTTPS,
  redirecciones a HTTP o a otro origen, y fragmentos.
- Timeouts de conexión y lectura; máximo 3 redirecciones.
- Descarga progresiva con hash incremental; el archivo completo nunca se
  carga en memoria.

## Integridad

- La firma Ed25519 cubre los bytes exactos del catálogo.
- El hash SHA-256 del archivo descargado se compara con el catálogo firmado
  antes de cualquier extracción.
- El paquete extraído se valida con el validador de manifiestos existente y
  se comprueba que ID y versión coinciden con la entrada del catálogo.
- El módulo remoto delega la importación a la biblioteca local; no aplica
  rices ni modifica el escritorio.

## Extracción

Cada entrada tar se valida antes de escribir: rutas relativas seguras, sin
enlaces, dispositivos, FIFOs ni bits especiales. Se limitan tamaño,
descomprimido total, número de archivos y profundidad. No se restauran
propietarios ni atributos del archivo.

## Concurrencia y bloqueos

Orden global: biblioteca -> estado -> configuración. Las transferencias de
red se realizan sin mantener bloqueos de escritorio; estos se adquieren solo
para publicar el catálogo, importar y registrar procedencia. Las condiciones
de confianza se reevalúan antes de importar.

## Limitaciones

- No es un sistema completo tipo TUF: no hay rotación de claves,
  delegación, hashed bins ni revocación criptográfica distribuida.
- Dependencia del reloj local para expiración.
- Una clave válida no garantiza que el contenido sea confiable.
- Las verificaciones gráficas y de seguridad heredadas siguen pendientes.
