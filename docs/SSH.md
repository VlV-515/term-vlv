# SSH: una conexión para la terminal y los archivos

**Resultado:** funciona. El administrador de archivos usa la conexión que abrió la terminal,
con un solo inicio de sesión y sin volver a pedir la contraseña.

Las pruebas están en `src-tauri/src/connection.rs`, `terminal.rs` y `files.rs`:

```bash
cargo test --manifest-path src-tauri/Cargo.toml
```

Usa el OpenSSH del Mac: un servidor temporal en `127.0.0.1`, un zsh en una pseudoterminal y una
llave que pide contraseña. No lee `~/.ssh` ni se conecta a otros equipos.

## Cómo funciona

1. Cada panel tiene su propia carpeta privada para sus conexiones.
2. La integración con zsh define `ssh` como función y agrega `ControlMaster`, `ControlPath` y
   `ControlPersist`. La persona escribe `ssh servidor` como siempre.
3. Al iniciar sesión aparece un socket en esa carpeta, con un número nuevo para cada conexión.
   **Esa es la detección de SSH**: no hay que interpretar el comando ni la salida.
4. La app abre `ssh -s … sftp` por ese socket y habla SFTP con `russh-sftp`.
5. Al terminar `ssh`, la función avisa qué número acabó y la app cierra solo esa conexión.

Los túneles (`-N`, `-f`), las sesiones en segundo plano y las opciones que ya manejan una conexión
(`-O`, `-S`, `-M`, `-W`…) usan el `ssh` normal, sin compartir nada.

## Qué se comprobó

| Caso | Resultado |
| --- | --- |
| Listar, crear, mover, leer y borrar | Funciona; el servidor registra un solo inicio de sesión |
| Usar la terminal y dos canales de archivos a la vez | Funciona |
| Primera lista de archivos | 30 ms, en el mismo Mac |
| Archivo de 32 MB | Llega completo en ambos sentidos |
| Se corta la conexión | Los archivos dan error pronto, sin colgarse ni pedir contraseña |
| El servidor no permite SFTP o limita las sesiones a una | Los archivos fallan; la terminal sigue |
| Dos paneles al mismo servidor | Conexiones independientes |

## Decisiones para la app

- **`ControlPersist` es obligatorio.** Sin él, escribir `exit` con los archivos abiertos deja
  la terminal colgada. La app cierra la conexión con `ssh -O exit` al cerrar el panel.
- **Los sockets van en una carpeta corta con permisos `0700`, dentro de `/tmp`.** macOS limita la
  ruta a 104 bytes y la carpeta temporal normal puede no caber.
- **El canal de archivos nunca se conecta por su cuenta.** Lleva `BatchMode=yes` y
  `ProxyCommand=/usr/bin/false`: si la conexión ya no existe, falla.
- **La interfaz dice de qué servidor habla.** Si el panel ya está en otro, la operación falla en
  vez de tocar los archivos equivocados.
- **Dos lugares pueden ser el mismo.** Antes de copiar o mover, la app deja una marca en el destino
  y mira si el origen también la ve. Así no borra un archivo al reemplazarlo por sí mismo.
- **Cada panel pide su propia contraseña**, igual que hoy en cualquier terminal.

## Límites y pendientes

- Falta probar con servidores reales: contraseña del servidor, segundo factor, `ProxyJump` y
  redes lentas. El inicio de sesión lo sigue haciendo `ssh`, así que no debería cambiar.
- Solo detecta el `ssh` escrito en zsh. `command ssh`, otro shell o un script no pasan por la función.
- Desde un servidor, saltar a otro no cambia los archivos: siguen en el primero.
- Con una sesión detenida (`Control-Z`), los archivos vuelven al continuarla con `fg`.
- Una conexión que la persona ya comparte con su propio `ControlPath` no se reutiliza.
