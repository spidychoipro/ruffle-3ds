# Ruffle 3DS

[English](../README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [Español](README.es.md) · [Português (BR)](README.pt-BR.md) · [Français](README.fr.md) · [Deutsch](README.de.md)

Este es un fork de [Ruffle](https://github.com/ruffle-rs/ruffle) para probar un frontend nativo de Nintendo 3DS. No es una versión oficial. Los informes de errores y las peticiones van en la pestaña [Issues](https://github.com/spidychoipro/ruffle-3ds/issues).

## Estado actual

Estamos en el hito de **integración del núcleo**, todavía no es un puerto jugable.

Verificado por compilación:

- `ruffle_3ds.3dsx` se compila de forma cruzada con `cargo-3ds`.
- `cargo check` y `cargo fmt --check` pasan en el host.

Implementado en el código, pero todavía no ejecutado en consola ni emulador:

- La app muestra una cuadrícula de teselas de texto inspirada en el homebrew launcher en la pantalla inferior y los detalles del archivo en la superior, para elegir `.swf` de `sdmc:/3ds/ruffle/`.
- Al elegir un archivo lo lee de la SD, lo analiza con `ruffle_core`, crea un reproductor con backends nulos, avanza fotogramas y muestra tiempos de bucle y memoria de la aplicación en la pantalla superior.
- El analizador, la línea de tiempo, ActionScript y las abstracciones de backend son las del código original.

Todavía no funciona:

- El SWF no se dibuja. El renderer es `NullRenderer` y descarta los comandos.
- No hay audio, decodificación de vídeo, guardado, red, Stage3D, filtros ni PixelBender.
- Todavía no hay Citro3D; solo se enlaza `libctru`.
- Que compile no significa que esté probado en consola o emulador.
- No se garantiza que cualquier juego Flash funcione. AVM2 no se puede desactivar con una opción de compilación.

El primer objetivo es New 3DS / New 2DS XL. Los modelos antiguos no son la prioridad del primer renderer.

## Instalar y ejecutar

Crea esta carpeta en la SD:

```text
sdmc:/3ds/ruffle/
```

Copia tus archivos `.swf` allí. Para generar un archivo pequeño y original:

```sh
python frontend-3ds/fixtures/generate_tiny_swf.py
```

Copia `frontend-3ds/fixtures/tiny.swf` a `sdmc:/3ds/ruffle/`. Para enviarlo por red:

```sh
3dslink target/armv6k-nintendo-3ds/release/ruffle_3ds.3dsx
```

Controles:

- Cruceta / Circle Pad: mover la selección
- A: ejecutar el SWF seleccionado
- B / L: página anterior; B también sale de la ejecución
- R: página siguiente
- X: actualizar la lista
- START: salir

## Compilación

El objetivo 3DS es Tier 3 y necesita Rust nightly con `build-std`. El resto de Ruffle sigue la política de Rust estable del proyecto original.

Necesitas:

- devkitPro con `devkitARM`, `libctru`, `3dslink`, `3dsxtool` y `smdhtool`
- Rust nightly con `rustfmt`
- `cargo-3ds`
- Java en `PATH`, porque `ruffle_core` compila los globals de AVM1 y AVM2

```sh
rustup toolchain install nightly --component rustfmt
cargo install cargo-3ds
```

En Windows, configura las rutas antes de compilar:

```powershell
$env:DEVKITPRO = 'C:/devkitPro'
$env:DEVKITARM = 'C:/devkitPro/devkitARM'
$env:PATH = 'C:\devkitPro\devkitARM\bin;C:\devkitPro\tools\bin;C:\Program Files\LLVM\bin;' + $env:PATH
```

En Linux/macOS ajusta `DEVKITPRO` y `DEVKITARM` a tu instalación.

```sh
export DEVKITPRO=/opt/devkitpro
export DEVKITARM=/opt/devkitpro/devkitARM
```

Compila:

```sh
cargo +nightly 3ds build --release -p ruffle_3ds
```

El resultado está en `target/armv6k-nintendo-3ds/release/ruffle_3ds.3dsx`. Sin devkitPro puedes hacer solo la comprobación de host:

```sh
cargo check -p ruffle_3ds
cargo fmt --all -- --check
```

## Licencia

Ruffle tiene doble licencia Apache-2.0 o MIT. `frontend-3ds/vendored/ctru-sys` procede de rust3ds/ctru-rs y mantiene su licencia zlib. Consulta [LICENSE.md](../LICENSE.md).
