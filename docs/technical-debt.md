# Deuda técnica y verificaciones pendientes

Este documento conserva las verificaciones que RiceKit v0.1.2 no pudo
completar. v0.2.0 NO las sustituye ni las declara aprobadas.

| ID | Descripción | Riesgo | Severidad | Estado | Entorno requerido | Criterio de resolución | Versión objetivo |
| --- | --- | --- | --- | --- | --- | --- | --- |
| TD-001 | Aplicación real de rices en Hyprland | Cambios no verificados en el compositor | HIGH | SKIPPED | VM desechable con sesión Hyprland | Aplicar dos rices distinguibles y verificar valores activos | v0.3.0 |
| TD-002 | Recuperación ante configuración inválida de Hyprland | Sesión rota sin rollback probado | HIGH | SKIPPED | Escritorio de pruebas | Config inválida -> error detectado -> rollback -> sesión viva | v0.3.0 |
| TD-003 | Ciclo de vida real de componentes | Procesos gestionados no verificados | MEDIUM | PARTIAL (sintético) | Escritorio de pruebas | Start/stop/restart de Waybar e Hyprpaper con PID verificado | v0.3.0 |
| TD-004 | Ejecución como root | Permisos incorrectos | MEDIUM | SKIPPED | Entorno desechable con root autorizado | Rechazo de apply/backup/rollback/recover | v0.3.0 |
| TD-005 | Red aislada | Dependencias remotas inadvertidas | LOW | SKIPPED | namespace de red | Ejecutar todos los comandos sin red | v0.3.0 |
| TD-006 | Recuperación ante ENOSPC | Estado inconsistente por falta de espacio | HIGH | SKIPPED | tmpfs pequeña o inyección ENOSPC | Error detectado y recuperación posterior | v0.3.0 |
| TD-007 | cargo audit | Vulnerabilidades desconocidas | MEDIUM | SKIPPED | cargo-audit instalado | `cargo audit` sin findings o excepciones documentadas | v0.3.0 |
| TD-008 | Endurecimiento TOCTOU adicional | Sustitución de archivos entre validación y escritura | MEDIUM | PARTIAL | entorno con inyección de carreras | openat2/O_NOFOLLOW en todas las escrituras | v0.3.0 |
| TD-009 | Reparación de staging abandonado | Restos de importaciones interrumpidas | LOW | PARCIAL | biblioteca con interrupciones | Limpieza segura sin perder evidencia | v0.2.x |

## Notas de v0.2.0

- Las pruebas de biblioteca local no sustituyen la integración gráfica.
- La verificación de integridad SHA-256 no implica confianza en el contenido.
- Los favoritos pertenecen al ID del rice, no a una versión concreta.

## Ampliación v0.3.0

| ID | Descripción | Riesgo | Severidad | Estado | Entorno requerido | Criterio de resolución | Versión objetivo |
| --- | --- | --- | --- | --- | --- | --- | --- |
| TD-010 | HTTPS con certificado real | TLS no probado con CA pública | MEDIUM | PARTIAL (HTTP local firmado) | repositorio HTTPS de prueba | sincronización con certificado válido | v0.4.0 |
| TD-011 | Rotación de claves y revocación distribuida | No es TUF | MEDIUM | NOT_IMPLEMENTED | diseño de política | implementar delegación/revocación | v0.4.0+ |
| TD-012 | Agotamiento de espacio durante descarga | Estado inconsistente | HIGH | SKIPPED | tmpfs/ENOSPC | recuperación verificada | v0.4.0 |
| TD-013 | Cargo audit | Vulnerabilidades desconocidas | MEDIUM | SKIPPED | cargo-audit instalado | auditoría sin findings | v0.4.0 |
| TD-014 | Descarga interrumpida por red real | Paquetes parciales | MEDIUM | PARTIAL (SIGKILL local) | servidor con cortes controlados | sin registros incompletos | v0.4.0 |

La incorporación de repositorios remotos aumenta la prioridad de TD-006,
TD-007, TD-008 y TD-012..014. No se declara distribución segura mientras
continúen pendientes.

## Ampliación v0.4.0

| ID | Descripción | Riesgo | Severidad | Estado | Entorno requerido | Criterio de resolución | Versión objetivo |
| --- | --- | --- | --- | --- | --- | --- | --- |
| TD-015 | Instalación real con Pacman | Paquetes no verificados en VM | HIGH | SKIPPED | VM Arch desechable autorizada | Ciclo check/plan/install/verify real | v0.5.0 |
| TD-016 | Separación de privilegios real | sudo no probado con root | HIGH | SKIPPED | entorno desechable con root | rechazo como root y elevación puntual | v0.5.0 |
| TD-017 | ENOSPC durante instalación | Estado inconsistente | HIGH | SKIPPED | tmpfs/ENOSPC | recuperación verificada | v0.5.0 |
| TD-018 | TLS real con CA pública | Catálogo no verificado contra CA real | MEDIUM | SKIPPED | repositorio HTTPS de prueba | sync con certificado válido | v0.5.0 |
| TD-019 | cargo audit | Vulnerabilidades desconocidas | MEDIUM | SKIPPED | cargo-audit instalado | auditoría sin findings | v0.5.0 |
| TD-020 | Paquetes virtuales/proveedores | Ambigüedad no resuelta | LOW | PARTIAL | casos con provides reales | selección explícita probada | v0.5.0 |

Mientras TD-015..TD-019 sigan pendientes, la instalación privilegiada
permanece deshabilitada por defecto y no se declara segura para uso general.
