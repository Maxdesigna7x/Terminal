# Terminal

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
