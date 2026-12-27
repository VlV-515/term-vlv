# Term vlv: plan de v0.1.0

Terminal para macOS con pestañas verticales, marcadores, favoritos, historial y
administrador de archivos por SSH. Parte de la familia `vlv`.

**Estado:** características aprobadas. Falta aprobar el [demo](demo/index.html) antes de programar.

## Base técnica

- Tauri 2, Rust, Svelte 5 y xterm.js, como Paste vlv y Nexus vlv.
- Rust maneja procesos, SSH, archivos, historial y datos guardados. La interfaz solo dibuja.
- SSH usa el `ssh` del sistema y `~/.ssh/config`. La app no guarda contraseñas ni llaves.
- Tokens Ayu e iconos Lucide de la familia. Inglés inicial y español.
- Empaquetado: `./scripts/package-app.sh && open "dist/Term vlv.app"`.

## Etapas

Cada etapa termina con pruebas y al menos un commit.

| Etapa | Contenido |
| --- | --- |
| 0. Prueba de SSH | Confirmar que el administrador reutiliza la conexión abierta sin pedir otra vez la contraseña |
| 1. Base | Proyecto, logo, tokens, idiomas, menú, `package-app.sh` y Acerca de |
| 2. Terminal | Sesiones, integración con zsh, buscar, enlaces, pegado seguro y temas Ayu |
| 3. Pestañas | Panel izquierdo, grupos, paneles divididos, restaurar sesión y aviso al terminar |
| 4. Biblioteca | Marcadores con carpetas, favoritos con variables, historial, importación de zsh y paleta `⌘K` |
| 5. SSH y archivos | Servidores, detección, administrador remoto y local, operaciones, transferencias y marca de producción |
| 6. Respaldo | Exportar e importar favoritos, marcadores y ajustes. Última función de v0.1.0 |
| 7. Cierre | README, `docs/`, guía para agentes, reglas y skill del proyecto |

## Marcadores

Funcionan como los favoritos de un navegador: carpetas dentro de carpetas para agrupar
por proyecto. Cada marcador apunta a una carpeta del Mac, un servidor o una carpeta de un
servidor. Se ordenan arrastrando o desde el menú. **Abrir todo** crea un grupo de pestañas.

## Respaldo

Un archivo con favoritos, marcadores y ajustes. No incluye historial, contraseñas ni llaves.
Al importar se elige combinar o reemplazar.

## Después de v0.1.0

Ventana rápida, perfiles, bloques, sugerencias, escribir en varias terminales, editar
archivos remotos, seguir la carpeta del shell remoto, reconectar y túneles.

## Fuera del producto

Editor de entrada tipo Warp, IA integrada, cuentas y sincronización en la nube.

## Límites conocidos

- Si desde un servidor se salta a otro, el administrador sigue en el primero.
- Restaurar sesión recupera pestañas, carpetas y distribución, no procesos.
