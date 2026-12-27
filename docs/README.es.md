# Ruffle 3DS

Un fork no oficial y experimental de [Ruffle](https://github.com/ruffle-rs/ruffle) que reproduce archivos Flash (`.swf`) en una Nintendo 3DS. Deja un SWF original en una carpeta de la tarjeta SD y ejecútalo, sin conversión ni ajustes por juego. El objetivo es un **reproductor Flash de propósito general**: las correcciones se hacen al nivel de las funciones de Flash (renderizado, entrada, almacenamiento), no con parches para cada juego.

> **Estado: temprano y experimental.** Algunos SWF funcionan; muchos todavía no funcionan correctamente. Las correcciones fusionadas más recientes **no se han verificado en hardware real**: consulta [Problemas conocidos](#problemas-conocidos). Los resultados en el emulador (Azahar) no constituyen una validación en hardware real.

[English](../README.md) · [한국어](README.ko.md) · [日本語](README.ja.md) · [Español](README.es.md) · [Português (BR)](README.pt-BR.md) · [Français](README.fr.md) · [Deutsch](README.de.md)

## Instalación

### CIA (menú HOME, mediante código QR de FBI)

La versión de prueba publicada más reciente es [3ds-v0.1.1-test](https://github.com/spidychoipro/ruffle-3ds/releases/tag/3ds-v0.1.1-test). En FBI, elige **Remote Install → Scan QR Code** y escanea la imagen QR de la página de la versión, o descarga `ruffle_3ds.cia` e instálalo manualmente.

Nota: esa versión es anterior a las correcciones de fluidez del lanzador y de la ruta GPU fusionadas después. Hay preparada una versión más nueva con QR, pero aún no está publicada; hasta entonces, [compila desde el código fuente](#compilación) para obtener el código más reciente.

### 3DSX (Homebrew Launcher)

Descarga `ruffle_3ds.3dsx` de la misma versión (o compílalo), cópialo en `sdmc:/3ds/` y ejecútalo desde Homebrew Launcher. También puedes enviarlo por red:

```sh
3dslink target/armv6k-nintendo-3ds/release/ruffle_3ds.3dsx
```

## Uso

Crea esta carpeta en la tarjeta SD y copia en ella tus propios archivos `.swf`:

```text
sdmc:/3ds/ruffle/
```

Inicia la aplicación, elige un archivo de la lista y pulsa **A** para ejecutarlo. El escenario se escala a la pantalla superior de 400x240 manteniendo su relación de aspecto (con bandas negras, sin estirarlo). Tanto los juegos en coreano como en inglés son objetivos; el texto con fuentes incrustadas se renderiza, mientras que el texto dinámico que depende de una fuente del dispositivo puede que aún no aparezca ([#26](https://github.com/spidychoipro/ruffle-3ds/issues/26)).

### Si no arranca en hardware real: solución temporal `software`

Si la aplicación no arranca o no muestra nada en una 3DS real, crea un archivo vacío (o una carpeta) llamado `software` dentro de `sdmc:/3ds/ruffle/`:

```text
sdmc:/3ds/ruffle/software
```

Esto fuerza el renderizador por software de la CPU y omite la inicialización de la GPU (Citro3D). Es una solución temporal, no una corrección: el renderizado por software es más lento y los mapas de bits usan muestreo por vecino más cercano, por lo que las imágenes escaladas se ven más ásperas. El fallo de la ruta GPU en hardware real se sigue en [#24](https://github.com/spidychoipro/ruffle-3ds/issues/24); hay una corrección fusionada, pero **aún no se ha verificado en hardware real**, así que informa de si la versión más reciente funciona sin el archivo `software` e incluye `gpu_trace.log` si está presente.

Otros archivos de indicadores para desarrolladores en la misma carpeta: `dev` (modo de desarrollador, activa `auto`), `diag` (patrón de prueba del búfer de fotogramas), `capture` (escribe PPM del búfer de fotogramas). Los registros van a `run.log`.

### Controles

Explorador de archivos:

| Entrada | Acción |
|---|---|
| Cruceta | Seleccionar |
| A | Abrir carpeta / ejecutar SWF |
| B | Carpeta superior |
| L / R | Página anterior / siguiente |
| X | Actualizar |
| START | Salir |

En el juego:

| Entrada de 3DS | Entrada de Flash |
|---|---|
| Cruceta / Circle Pad | Teclas de flecha |
| A | Enter |
| B | Escape |
| X | Tecla X |
| Y | Tecla Y |
| L | Shift |
| R | Control |
| Pantalla táctil (pantalla inferior) | Movimiento / clic del ratón |
| L + R | Clic del ratón |
| SELECT + START | Volver a la lista de archivos |

Espacio, Z y WASD **aún no están asignados** ([#21](https://github.com/spidychoipro/ruffle-3ds/issues/21)), por lo que los juegos que los necesitan (o WASD y las teclas de flecha a la vez) aún no se pueden jugar correctamente.

## Problemas conocidos

Hechos verificados, separados de las especulaciones; los detalles y las pruebas están en cada issue.

- [#24](https://github.com/spidychoipro/ruffle-3ds/issues/24) La ruta GPU (Citro3D) falla en hardware real; se necesita la solución temporal del archivo `software`. Corrección fusionada, verificación en hardware real pendiente.
- [#32](https://github.com/spidychoipro/ruffle-3ds/issues/32) No hay base de caché de mapas de bits fuera de pantalla (`render_offscreen`/`BitmapData`), de la que dependen los filtros y los juegos con muchos mapas de bits.
- [#31](https://github.com/spidychoipro/ruffle-3ds/issues/31) Los filtros (Blur/Glow/etc.) se aproximan o se ignoran; los juegos con muchos filtros pueden verse mal o funcionar lentamente.
- [#14](https://github.com/spidychoipro/ruffle-3ds/issues/14) Algunos SWF muestran una pantalla blanca solo con sonido.
- [#13](https://github.com/spidychoipro/ruffle-3ds/issues/13) Algunos SWF congelan la consola justo después de cargar.
- [#12](https://github.com/spidychoipro/ruffle-3ds/issues/12) Los sprites pueden aparecer volteados boca abajo.
- [#25](https://github.com/spidychoipro/ruffle-3ds/issues/25) Los degradados son aproximaciones por color de vértice; los degradados radiales/repetidos son imprecisos.
- [#26](https://github.com/spidychoipro/ruffle-3ds/issues/26) No hay ninguna fuente del dispositivo registrada; el texto dinámico en coreano/inglés puede no aparecer.
- [#21](https://github.com/spidychoipro/ruffle-3ds/issues/21) La entrada Espacio/Z/WASD no está asignada; la entrada de doble eje (WASD + flechas) aún no es compatible.
- [#22](https://github.com/spidychoipro/ruffle-3ds/issues/22) Los archivos externos, los guardados SharedObject y los backends de red no están conectados.
- [#33](https://github.com/spidychoipro/ruffle-3ds/issues/33) La carga dinámica de AVM2 (`loadBytes`) y las dependencias de red/proyector necesitan un manejo elegante de los fallos.
- [#17](https://github.com/spidychoipro/ruffle-3ds/issues/17) / [#18](https://github.com/spidychoipro/ruffle-3ds/issues/18) AlphaMask y los modos de mezcla (Blend) están incompletos.

No son objetivos con la calidad original: el contenido pesado AS3/Stage3D/vídeo/red, las escenas vectoriales complejas a 60 fps en una 3DS original, las texturas individuales de más de 1024x1024 y la compatibilidad exacta píxel a píxel con todos los modos de mezcla/filtros. Los juegos pesados que un port nativo para 3DS podría ejecutar con fluidez son objetivos de optimización, no se descartan de plano.

## Compilación

El objetivo 3DS es de nivel 3 (Tier 3) y necesita una cadena de herramientas Rust nightly con `build-std`. El resto de Ruffle sigue la política de Rust estable del proyecto original.

Requisitos:

- devkitPro con `devkitARM`, `libctru`, `3dslink`, `3dsxtool` y `smdhtool`
- Rust nightly con `rustfmt`
- `cargo-3ds`
- Java en `PATH`, porque `ruffle_core` compila los globals del reproductor tanto de AVM1 como de AVM2
- Python 3 solo si se regenera el SWF de prueba (fixture)

Instala la parte de Rust:

```sh
rustup toolchain install nightly --component rustfmt
cargo install cargo-3ds
```

En Windows, configura las rutas de devkitPro para el shell antes de compilar:

```powershell
$env:DEVKITPRO = 'C:/devkitPro'
$env:DEVKITARM = 'C:/devkitPro/devkitARM'
$env:PATH = 'C:\devkitPro\devkitARM\bin;C:\devkitPro\tools\bin;C:\Program Files\LLVM\bin;' + $env:PATH
```

En Linux o macOS, usa las rutas de tu instalación de devkitPro, por ejemplo:

```sh
export DEVKITPRO=/opt/devkitpro
export DEVKITARM=/opt/devkitpro/devkitARM
```

Compila el 3DSX:

```sh
cargo +nightly 3ds build --release -p ruffle_3ds
```

Resultado: `target/armv6k-nintendo-3ds/release/ruffle_3ds.3dsx`.

En Windows, compila y empaqueta el CIA (esto también regenera el banner/SMDH) desde la raíz del repositorio:

```powershell
powershell -ExecutionPolicy Bypass -File .\frontend-3ds\build-cia.ps1
```

Resultados: `target/armv6k-nintendo-3ds/release/ruffle_3ds.{cia,3dsx,elf,smdh}`.

También hay disponible una comprobación en el host que no necesita devkitPro:

```sh
cargo check -p ruffle_3ds
cargo fmt --all -- --check
```

### Emulador Azahar

Azahar es el único emulador que se usa para este fork. En Windows, su tarjeta SD virtual está por defecto en `%APPDATA%\Azahar\sdmc`. Copia allí la compilación y abre el `.3dsx` directamente. Es normal que aparezca una advertencia de `3dsx` en el registro de Azahar. La velocidad y el renderizado del emulador no demuestran el comportamiento en hardware real.

### Parche de `ctru-sys` para Windows

`ctru-sys` 0.5.0 genera bindings de bindgen vacíos cuando las rutas de devkitPro contienen barras invertidas de Windows. Este fork lo parchea localmente en `frontend-3ds/vendored/ctru-sys` y lo aplica mediante `[patch."https://github.com/rust3ds/ctru-rs"]` en el `Cargo.toml` raíz. La copia vendorizada es solo código fuente, lleva el aviso zlib del proyecto original y no contiene código de Citro3D.

## Documentación

- [README del frontend](../frontend-3ds/README.md) — detalles de implementación, diagnósticos y notas de validación
- [Notas sobre la estructura de Flash (en coreano)](../frontend-3ds/docs/flash-structure-ko.md) — etiquetas SWF, AVM1/AVM2, canalización de renderizado, caché fuera de pantalla y cómo se corresponden con las limitaciones de la 3DS

## Estructura del repositorio

- `frontend-3ds` - frontend nativo de 3DS, explorador de la tarjeta SD, backends de renderizado y parche vendorizado de `ctru-sys`
- `core` - núcleo, analizador, línea de tiempo, ActionScript y estado del reproductor del Ruffle original
- `render` - rasgos de renderizado y backend nulo del proyecto original
- `video` - rasgos de vídeo y backend nulo del proyecto original
- `swf` - analizador SWF del proyecto original
- `docs` - README de inicio rápido traducidos

La mayor parte de este repositorio es el Ruffle original; el trabajo propio del fork está en `frontend-3ds`. La documentación del proyecto original sigue aplicándose al código compartido: [CONTRIBUTING.md](../CONTRIBUTING.md), [LICENSE.md](../LICENSE.md) y la [wiki de Ruffle](https://github.com/ruffle-rs/ruffle/wiki).

## Contribuir

Los informes de errores y las peticiones van en la [pestaña Issues](https://github.com/spidychoipro/ruffle-3ds/issues). Incluye el modelo de tu 3DS (original/New), el firmware, el commit de la compilación o la etiqueta de la versión, si se usó la solución temporal `software`, el nombre/origen del SWF y lo que esperabas que ocurriera. Adjunta `run.log` / `gpu_trace.log` cuando estén disponibles.

Las correcciones deben apuntar a funciones generales de Flash, no a juegos individuales: si un juego falla, el informe útil es qué función de Flash utiliza (máscara, filtro, BitmapData, teclas de entrada, almacenamiento) para que el reproductor pueda corregirse para todos los juegos que la usen.

Este fork sigue la [política sobre herramientas de IA](../CONTRIBUTING.md#ai-tool-use-policy) del proyecto original; los parches asistidos por LLM deben etiquetarse como tales y no deben volcar código sin probar.

## Licencia

Ruffle tiene doble licencia Apache-2.0 o MIT, a tu elección. El parche vendorizado de `ctru-sys` procede de rust3ds/ctru-rs y se mantiene bajo su licencia zlib. Consulta [LICENSE.md](../LICENSE.md) para ver toda la información sobre terceros.
