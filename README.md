# TorrentFlow

Cliente BitTorrent de escritorio para Windows x64, con interfaz en español. Abre un archivo `.torrent` o pega un enlace magnet, elige qué archivos quieres descargar y dónde guardarlos. Las transferencias se realizan directamente desde tu equipo.

[Versiones](https://github.com/humber42/TorrentFlow/releases) · [Guía de conexión](docs/conectividad.md) · [Reportar un problema](https://github.com/humber42/TorrentFlow/issues) · [Licencia](LICENSE)

## Instalación

Busca el instalador `TorrentFlow_<versión>_x64-setup.exe` en [Releases](https://github.com/humber42/TorrentFlow/releases). Si la versión que buscas aún no tiene instalador publicado, puedes [compilarla desde el código fuente](#compilar-desde-el-código-fuente).

El instalador de la versión 0.3.1 se distribuye sin firma digital. La aplicación requiere Microsoft Edge WebView2.

Para actualizar, elige **Salir** en el menú de TorrentFlow de la bandeja de Windows y ejecuta el nuevo instalador. Al volver a abrir la aplicación, TorrentFlow verifica los archivos parciales y mantiene en pausa las descargas que habías pausado.

## Primera descarga

1. Arrastra un archivo `.torrent` a la ventana o pulsa **Añadir torrent**. Si usas un magnet, pega el enlace y pulsa **Ver contenido**.
2. Marca los archivos o carpetas que quieras conservar. Revisa el tamaño de la selección y el espacio disponible en la carpeta de destino.
3. Pulsa **Descargar**. TorrentFlow crea una carpeta independiente para cada torrent.

Pulsa el nombre de la descarga para ver el progreso de cada archivo y los pares conectados. En **Configuración** puedes limitar la velocidad de subida y bajada, cambiar la carpeta predeterminada y elegir cuántas descargas ejecutar a la vez.

**Cerrar la ventana** deja TorrentFlow en la bandeja de Windows por defecto. Para detener la aplicación por completo, elige **Salir** en la bandeja.

**Quitar una descarga** permite conservar los archivos en el disco. La opción de eliminarlos requiere confirmación y borra los archivos seleccionados de forma permanente.

## Preguntas frecuentes

### ¿Por qué veo semillas pero la velocidad sigue en 0 B/s?

El tracker indica cuántas semillas conoce. Para recibir datos, TorrentFlow tiene que conectarse a un par que tenga las piezas que te faltan y acepte enviarlas.

Abre **Pares** en el detalle de la descarga. Si no hay conexiones, pulsa **Reintentar conexión**. Si ocurre con varios torrents, prueba **Configuración → Probar conectividad actual**. La [guía de conexión](docs/conectividad.md) explica los estados de espera, los perfiles de red y la apertura opcional de puertos.

### ¿TorrentFlow comparte archivos?

Durante la descarga, otros pares pueden recibir piezas que tu equipo ya descargó. Al completar la selección, TorrentFlow detiene la transferencia. Usa la aplicación con contenido que tengas derecho a descargar y compartir.

### ¿Dónde se guarda el historial?

TorrentFlow guarda el historial, las preferencias y los metadatos en `%LOCALAPPDATA%\app.torrentflow.desktop\flow.db`. Los archivos descargados quedan en la carpeta que elegiste al añadir el torrent.

## Compilar desde el código fuente

TorrentFlow usa [Tauri 2](https://v2.tauri.app/), Rust y [librqbit](https://github.com/ikatson/rqbit) para el motor de descargas. La interfaz está escrita en React y TypeScript.

En Windows x64 necesitas Git, Node.js 24, Rust estable 1.91 o posterior con MSVC, Visual Studio Build Tools con las herramientas de escritorio de C++, Windows SDK y WebView2.

```powershell
git clone https://github.com/humber42/TorrentFlow.git
cd TorrentFlow
npm.cmd ci
npm.cmd run package
```

El instalador queda en `src-tauri/target/release/bundle/nsis/`. La primera compilación requiere acceso a Internet.

Para ejecutar las pruebas de Rust desde la raíz del proyecto, usa `cargo test --workspace --release --locked --manifest-path src-tauri/Cargo.toml`. La [guía de pruebas](lab/README.md) incluye los ensayos de transferencia y sus resultados.

## Licencia

El código de TorrentFlow se distribuye bajo la [licencia Apache 2.0](LICENSE). Las dependencias conservan sus licencias originales. Consulta los [avisos de atribución](NOTICE) y las [licencias de terceros](THIRD_PARTY_LICENSES.md).
