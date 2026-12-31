# Terminal

> [!IMPORTANT]
> Esta versión ya no recibe mantenimiento. Las correcciones y mejoras se publican en **[Terminal Zero](https://github.com/Maxdesigna7x/Terminal-Zero)**. Si vas a instalar la aplicación, usa esa versión.

Terminal ultrarrápida y minimalista para Linux escrita en **Rust + GTK4 puro + VTE4** (`libvte-2.91-gtk4`), sin `libadwaita`, sin carga del catálogo de iconos del sistema y con `GSK_RENDERER=cairo` por defecto (~80 ms hasta el primer frame pintado).

## Características

- **Pestañas integradas en la barra superior** (38 px, sin barra extra):
  - **Pestaña activa:** píldora expandida con indicador de estado (`●`), número (`01`), proceso en primer plano (`bash`, `sudo`, `cargo`, etc.) y botón `×` para cerrar.
  - **Pestañas inactivas:** píldoras compactas (`02`, `03`, ...) con color de estado en segundo plano.
- **Estados reales detectados del PTY:**
  - **Neutro (blanco/gris):** en espera en el prompt.
  - **Azul:** comando ejecutándose en primer plano.
  - **Ámbar:** esperando contraseña (`sudo`, `passwd`, `ssh`, etc. — `ECHO=0`, `ICANON=1`).
- **Atajos modernos:**
  - `Ctrl+C`: Copiar
  - `Ctrl+V`: Pegar
  - `Ctrl+Q`: Cancelar comando (`SIGINT`)
  - `Ctrl+T`: Nueva pestaña (hereda el directorio actual)
  - `Ctrl+W`: Cerrar pestaña
  - `Ctrl+Tab` / `Ctrl+Shift+Tab` o `Alt+1..9`: Cambiar de pestaña
  - `Ctrl++` / `Ctrl+-` / `Ctrl+0`: Zoom de fuente

## Dependencias (Arch Linux)

```bash
sudo pacman -S gtk4 vte4 rust
```

## Compilar e instalar

```bash
./install.sh
```

Instala el binario en `~/.local/bin/term`, el icono SVG y el lanzador `term.desktop`.

## Ejecutar comandos desde otras aplicaciones

Usa `-e`, `--execute` o `--` para indicar el programa que debe abrirse en la primera pestaña. Coloca las opciones de Terminal antes del programa. Los argumentos siguientes se pasan directamente al proceso, incluidos los que contienen espacios.

```bash
term -e top
term --working-directory="$HOME" --execute bash
term -d /tmp -- bash -c 'pwd && exec bash'
```

La pestaña se cierra al terminar el proceso. Para usar tuberías, redirecciones u operadores como `&&`, invoca explícitamente un intérprete como `bash -c`. Al abrir `term` sin comando o crear otra pestaña con `Ctrl+T`, se inicia el intérprete habitual de `$SHELL`.

## Usar Terminal como predeterminada en GNOME

El instalador registra en `term.desktop` las opciones para ejecutar comandos (`X-TerminalArgExec=-e`) y elegir el directorio inicial (`X-TerminalArgDir=--working-directory=`). La elección de terminal predeterminada se configura por separado para cada usuario.

1. Comprueba que `~/.local/bin` esté en el `PATH` de la sesión gráfica. En Arch Linux, instala el lanzador con `sudo pacman -S xdg-terminal-exec` si aún no está disponible.
2. Pon `term.desktop` en la primera línea de `~/.config/xdg-terminals.list` y `~/.config/gnome-xdg-terminals.list`. Crea los archivos si faltan y conserva las demás entradas debajo.
3. Para aplicaciones que consultan `$TERMINAL`, guarda la línea `TERMINAL=term` en `~/.config/environment.d/80-term.conf`. Crea el directorio si hace falta y vuelve a iniciar sesión.

Comprueba la selección con `xdg-terminal-exec --print-id`. Debería mostrar `term.desktop`. Para probar la ejecución, abre una shell en tu carpeta personal con este comando.

```bash
xdg-terminal-exec --dir="$HOME" -- bash
```

Las aplicaciones que tienen una terminal propia configurada pueden requerir que elijas `term` en sus preferencias.

## Pruebas y rendimiento

```bash
cargo test --locked
cargo test --release --locked bench_poll_helpers -- --ignored --nocapture
./tools/bench.sh --rounds 7 --csv bench_term.csv
```

- `cargo test --locked`: ejecuta los tests unitarios de argumentos CLI, navegación circular de pestañas, límites de zoom, CSS embebido e inspección de PTY/`/proc` (sin requerir sesión gráfica).
- `./tools/bench.sh`: mide los helpers de sondeo `/proc`, el tiempo hasta el primer frame pintado (`term --bench` con min/mediana/promedio/p95), la memoria residente (`VmRSS` / `PSS`) y el throughput al imprimir 200,000 líneas.
