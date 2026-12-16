# Auditoría de licencias de TorrentFlow 0.3.1

Revisión del 16 de diciembre de 2026 para Windows x64 MSVC. El código propio utiliza Apache-2.0. Los derechos de los componentes externos se rigen por sus licencias originales.

## Resultado

| Grupo | Entradas | Tratamiento |
|---|---:|---|
| Cargo, dependencias normales | 401 | Se incluyen los avisos aunque algunas solo generen código durante la compilación. |
| Cargo, auxiliares | 37 | Se conservan también sus avisos. |
| Frontend | 8 | Se comprobaron los módulos emitidos por Vite y el CSS de Tailwind. Se incluyen los textos de licencia y la OFL de Inter. |
| npm, herramientas y opciones de plataforma | 109 | Inventariadas por versión y licencia. No se empaquetan sus ejecutables con la aplicación. |

El [inventario](licenses/THIRD_PARTY_NOTICES.txt) registra 555 entradas externas y 288 textos distintos. La revisión del grafo resuelto no encontró declaraciones GPL, AGPL, LGPL o SSPL. Se conservan los textos de licencias múltiples. Cuando falta el archivo de una dependencia con opción Apache-2.0 se incluye el texto Apache de la raíz. Se conservan los avisos de los dos componentes de rqbit modificados.

Los cinco paquetes Rust MPL-2.0 son cssparser, cssparser-macros, dtoa-short, option-ext y selectors. Se incluyen sus [fuentes originales](licenses/MPL-SOURCES.zip) en el directorio licenses. El ZIP contiene paquetes .crate comprimidos como tar.gz. Cada SHA-256 se compara con Cargo.lock. La licencia se aplica a los componentes cubiertos según las [secciones 3.1 a 3.3 de MPL 2.0](https://www.mozilla.org/en-US/MPL/2.0/). Lightning CSS y sus variantes de plataforma son herramientas de compilación.

## Procedencia de los textos complementarios

Se recuperaron del repositorio indicado en el manifiesto de cada paquete, en la revisión registrada por Cargo.

- [alloc-stdlib](https://github.com/dropbox/rust-alloc-no-stdlib/blob/0a81fd6928ea3b33c8cd484aa4575d50ffb98012/LICENSE)
- [assert_cfg](https://github.com/rodrimati1992/assert_cfg/blob/4799cdc4e5e1a94ef6bdb24d8c5e7a71c72e2601/LICENSE-ZLIB.md)
- [governor](https://github.com/boinkor-net/governor/blob/9f3a79dd47dd32acd589c562b8d4fefe99b93372/LICENSE)
- [webview2-com y webview2-com-sys](https://github.com/wravery/webview2-rs/blob/edc2caf886175ccaebe86078c9cfe1ae2a187328/LICENSE)
- [webview2-com-macros](https://github.com/wravery/webview2-rs/blob/dffa41a8a46d3f5565eefbff2de57d38d399f158/LICENSE)

## Reproducción

Desde la raíz, con Python 3.11 o superior, Node y Rust instalados, ejecutar en Windows x64.

~~~powershell
npm.cmd ci
cargo fetch --locked --manifest-path src-tauri/Cargo.toml --target x86_64-pc-windows-msvc
python lab/licenses.py --check
node lab/check-bundle.mjs
npm.cmd run package
~~~

Tras cambiar dependencias, revisar las licencias nuevas y las obligaciones adicionales. Ejecutar python lab/licenses.py sin --check para regenerar el inventario y las fuentes. Revisar cualquier cambio de las versiones asociadas a textos complementarios antes de publicar. Distribuir el instalador completo. Si se ofrece una versión portátil, conservar LICENSE, NOTICE y el directorio licenses junto al ejecutable.

La auditoría cubre las declaraciones y los textos de los paquetes de Cargo y npm para esta compilación. No certifica la titularidad del código, marcas o iconos, ni evalúa por separado los contratos del entorno de ejecución de Windows, WebView2 o las herramientas de instalación. La biblioteca Python libtorrent se utiliza solo en el laboratorio.
