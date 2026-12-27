# Term vlv: plan de v0.1.0

Terminal para macOS con pestañas verticales, marcadores, favoritos, historial y
administrador de archivos por SSH. Parte de la familia `vlv`.

**Estado:** etapas 0 y 1 terminadas. Sigue la etapa 2. Referencia visual: [demo](demo/index.html).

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
| 0. Prueba de SSH ✓ | El administrador reutiliza la conexión abierta sin pedir otra vez la contraseña. Ver [SSH](SSH.md) |
| 1. Base ✓ | Proyecto, logo, tokens, idiomas, menú, `package-app.sh` y Acerca de |
| 2. Terminal | Sesiones, integración con zsh, buscar, enlaces, pegado seguro y temas Ayu |
| 3. Pestañas | Panel izquierdo, orden, grupos, paneles divididos, tamaños ajustables, restaurar sesión y avisos |
| 4. Biblioteca | Ventanas pequeñas de marcadores, favoritos, historial y servidores: marcadores con carpetas, favoritos con variables, historial, importación de zsh y paleta `⌘K` |
| 5. SSH y archivos | Servidores, detección, administrador remoto y local, operaciones, transferencias y marca de producción |
| 6. Respaldo | Exportar e importar favoritos, marcadores y ajustes. Última función de v0.1.0 |
| 7. Cierre | README, `docs/`, guía para agentes, reglas y skill del proyecto |

## Pestañas y ventanas pequeñas

- El panel izquierdo es solo para pestañas. Aparece con dos o más y se oculta con `⌘B`.
  Si la persona lo oculta, sigue oculto hasta que lo vuelva a mostrar.
- Marcadores, favoritos, historial y servidores son iconos fijos en la barra superior. Cada
  uno abre una ventana pequeña junto a las pestañas, sin taparlas.
- Pestañas y grupos cambian de orden arrastrando. Las pestañas también con el menú o el teclado.
- El panel, el área de archivos y sus dos columnas cambian de tamaño. Doble clic restablece.

## Avisos

| Estado | Señal en la pestaña |
| --- | --- |
| Terminó | Brilla en verde, con la duración |
| Falló | Brilla en rojo |
| Espera respuesta | Foco encendido y brillo ámbar |

La señal sigue hasta abrir la pestaña. Con el panel oculto, su botón muestra cuántas hay.
En la pestaña abierta, el borde de la terminal destella una vez. Con la app en segundo
plano, se usa una notificación de macOS.

Terminar o fallar se sabe por la integración con zsh. Saber que un programa espera
respuesta no siempre es posible: se usan la campana de la terminal, los avisos `OSC 9` y
`OSC 777`, y preguntas conocidas como contraseñas o `y/n`.

## Atajos

| Acción | Atajo |
| --- | --- |
| Mostrar u ocultar pestañas | `⌘B` |
| Marcadores, favoritos, historial, servidores | `⇧⌘B`, `⇧⌘F`, `⇧⌘H`, `⇧⌘S` |
| Agregar marcador | `⌥⌘B` |
| Archivos | `⇧⌘E` |
| Paleta, buscar en la terminal | `⌘K`, `⌘F` |
| Nueva pestaña, cerrar | `⌘T`, `⌘W` |
| Ir a la pestaña 1 a 9 | `⌘1` a `⌘9` |
| Mover la pestaña | `⌥⌘↑`, `⌥⌘↓` |
| Dividir a la derecha, abajo | `⌘D`, `⇧⌘D` |
| Ajustes | `⌘,` |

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
