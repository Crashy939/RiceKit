# Modelo de confianza (v0.3.0)

RiceKit **no confía automáticamente** en un repositorio añadido ni en una clave
obtenida del mismo servidor. La confianza es explícita, local y por repositorio.

## Estados

| Estado | Significado |
| --- | --- |
| `UNTRUSTED` | No hay clave autorizada para el repositorio. |
| `TRUSTED_KEY` | El usuario autorizó una clave pública local. |
| `VERIFIED` | El catálogo fue firmado correctamente por esa clave y pasó las comprobaciones de secuencia y expiración. |
| `INVALID_SIGNATURE` | La firma no coincide con los bytes del catálogo. |
| `UNKNOWN_KEY` | La firma usa una clave no autorizada. |
| `EXPIRED` | El catálogo superó `expires_at`. |
| `REVOKED` | La clave o el repositorio fue deshabilitado localmente. |

## Reglas

- `ricectl repo add` no descarga nada y deja el repositorio sin confianza.
- `ricectl trust add` muestra el fingerprint y pide confirmación.
- Una clave autorizada para un repositorio no sirve para otro.
- `ricectl repo sync` verifica la firma antes de usar el catálogo.
- Un catálogo inválido no sustituye al último catálogo verificado.
- Un catálogo con secuencia menor se rechaza (protección contra downgrade).
- Una revocación de clave impide futuras verificaciones; los paquetes ya
  importados conservan su procedencia histórica, pero no se presentan como
  autorización vigente.

Una firma válida significa únicamente que el catálogo fue publicado por
quien controla esa clave. **No** significa que el contenido del rice sea
seguro ni que no ejecute código mediante la configuración de una aplicación.
