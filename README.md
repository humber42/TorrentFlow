# TorrentFlow 0.3.1

Cliente BitTorrent en español para Windows x64 con Tauri 2, React y librqbit.

## Compilar

Instala Rust estable MSVC 1.91 o posterior, Visual Studio Build Tools con C++ de escritorio y Windows SDK, Node.js 24 y WebView2. Desde PowerShell en la raíz ejecuta:

```powershell
npm.cmd ci
npm.cmd run build
cargo test --workspace --manifest-path src-tauri/Cargo.toml --release
npm.cmd run package
```

El instalador sin firma queda en src-tauri/target/release/bundle/nsis. La primera compilación requiere Internet para Cargo, npm y NSIS.

## Uso

Abre un archivo .torrent o pega un magnet. Espera los metadatos, marca los archivos y selecciona el destino. Se crea una carpeta exclusiva por torrent. Pulsa el nombre para consultar cada archivo. Al quitar la descarga puedes conservar los archivos. Si eliges borrarlos, se eliminan de forma permanente los archivos seleccionados. Evita sustituirlos manualmente durante la descarga.

La X oculta la ventana por defecto. Usa Salir en la bandeja para terminar. El historial y los metadatos se guardan en %LOCALAPPDATA%/app.torrentflow.desktop/flow.db. Al reiniciar se verifican los datos parciales. Los torrents sin pares pueden permanecer activos a velocidad cero. La red BitTorrent permite subir piezas durante la descarga. Al detectar el final el motor desconecta la tarea.



## Diagnóstico de red

Pulsa el icono de actividad junto a la descarga o su nombre. La pantalla distingue la verificación inicial, búsqueda de pares, espera de datos y descarga. El número de nodos DHT corresponde a la sesión completa.

Cada fila agrupa las consultas por protocolo, servidor y puerto. Las semillas corresponden al máximo informado por un tracker. Un guion indica un dato desconocido. Los 100 errores más recientes de cada tarea se mantienen en memoria hasta reiniciar la transferencia o cerrar la app. Se omiten parámetros de URL y direcciones de pares.

La versión local de librqbit-tracker-comms 9.1.0 (Apache-2.0, https://github.com/ikatson/rqbit) en src-tauri/vendor/tracker añade un observador de respuestas HTTP y UDP, admite conteos HTTP opcionales y limita a 25 segundos la espera HTTP.

Para probar un torrent oficial de Linux en una carpeta temporal ejecuta

    cargo run --release --manifest-path src-tauri/Cargo.toml -p transfer-tests --example linux -- RUTA_AL_TORRENT

La prueba espera la inicialización y mide hasta dos minutos de transferencia. Se detiene al detectar bytes recibidos y verificados, y elimina los archivos de prueba. No valida la ISO completa.


## Conectividad

La versión 0.3.0 conserva la base SQLite. Las preferencias anteriores reciben escucha entrante activa, puerto automático y µTP habilitado. UPnP está desactivado. Configuración permite elegir un puerto entre 1024 y 65535 o 0 para asignación automática. Guarda, sal desde la bandeja y vuelve a abrir la aplicación para aplicar los cambios. Si falla la escucha, la pantalla muestra la causa y el motor intenta seguir con TCP saliente.

Probar conectividad actual abre una conexión local al puerto TCP en uso y comprueba DNS y TCP hacia www.debian.org:443. No comprueba el acceso entrante desde otra red. La apertura automática usa portmapper para solicitar puertos mediante PCP, NAT-PMP o UPnP. Comprueba los resultados de TCP y UDP en Configuración. Una respuesta del router no demuestra accesibilidad desde otra red. La aplicación no modifica reglas del firewall.

El panel distingue semillas conectadas y anunciadas. El detalle conserva hasta 500 identificadores temporales de pares por descarga y 100 fallos recientes. Los horarios de reintento son estimaciones según la espera programada. Los datos se reinician al reanudar la transferencia. PEX se negocia con pares compatibles en torrents públicos.

src-tauri/vendor/engine contiene librqbit 9.1.0 bajo Apache-2.0 con TLS nativo de Windows, consulta de disponibilidad de µTP y observación de conexiones, negociación y reintentos. Ambas bibliotecas locales proceden de https://github.com/ikatson/rqbit. Al actualizar, revisar los parches locales y repetir las pruebas TCP y µTP.

## Actualizar desde 0.2

Elige **Salir** en el menú de la bandeja. Ejecuta el instalador de la nueva versión sobre la instalación anterior. No elimines la carpeta de datos. Se conservan el identificador de la aplicación y las tablas de SQLite. Las descargas pausadas mantienen su estado. Las activas se vuelven a verificar en el disco.

## Interpretar una descarga sin progreso

Abre el detalle de la tarea pulsando el título. El resumen distingue los pares que ofrecen alguna pieza pendiente de los que han enviado datos en el último intervalo. Las semillas de los trackers pueden ser antiguas, estar detrás de un NAT o no aceptar conexiones. Un recuento de semillas positivo con cero conexiones no identifica por sí solo la causa.

| Señal | Interpretación y acción |
|---|---|
| Sin conexiones | Revisa Pares y Trackers. Comprueba DNS y salida en Configuración. Prueba un torrent oficial bien distribuido en la misma red. |
| Esperando autorización | Hay piezas útiles pero las fuentes aún no permiten pedirlas. Se conservan esas conexiones. |
| Solicitudes pendientes | El cliente ya envió peticiones. Revisa el contador de bloques y el tiempo sin recibir datos. |
| Sin piezas disponibles | Ningún par con inventario conocido tiene las piezas necesarias. Se sigue buscando. |
| Verificando archivos | El motor comprueba los datos guardados antes de solicitar piezas. |

**Reintentar conexión** solicita revisar las tareas de petición. En torrents públicos puede iniciar una búsqueda DHT adicional, limitada a una cada dos minutos por tarea. La búsqueda adicional dura hasta 30 segundos. No borra archivos. A los 30 y 60 segundos de inactividad aparecen avisos. A los 120 se revisan las solicitudes, a los 180 se puede retirar un par redundante y a los 300 se puede reiniciar una tarea sin conexiones ni intentos pendientes. Se permiten hasta dos reinicios por hora. Con límite de bajada configurado se evitan rotación y reinicio. El seguimiento de cambios de direcciones de red se ejecuta cada diez segundos.

El gráfico conserva hasta 1.800 muestras y el registro hasta 100 eventos en memoria. El mapa agrupa las piezas en hasta 480 celdas. La exportación JSON se crea en Descargas, sin nombres de archivos, rutas, direcciones de pares, identificadores del torrent ni URL de trackers. Incluye tiempos y contadores, que pueden revelar hábitos de uso.

## Perfiles

| Perfil | Pares por tarea | Globales | Intentos salientes/s | Descargas iniciales |
|---|---:|---:|---:|---:|
| Ahorro | 64 | 150 | 5 | 2 |
| Equilibrado | 128 | 400 | 10 | 3 |
| Alto | 256 | 800 | 20 | 5 |

Puedes ajustar las simultáneas después de elegir perfil. Reinicia la aplicación para aplicar la configuración de red. El descubrimiento en red local y la apertura automática de puertos vienen desactivados. Activa el descubrimiento local únicamente si quieres anunciar torrents públicos en esa red. El mapeo automático solicita TCP y, con µTP activo, también UDP. Al salir, TorrentFlow solicita liberar los mapeos. Su eliminación depende del router. La interfaz de red la selecciona Windows.

## Reproducir las pruebas

El banco de comparación se ejecuta por separado. Usa Python x64 3.12 con el paquete libtorrent 2.1.3 solo para las pruebas. No se distribuye dentro del instalador. Ejecuta desde la raíz del proyecto.

~~~powershell
cargo build --release --manifest-path src-tauri/Cargo.toml -p transfer-tests --example bench
py -3.12 -m venv src-tauri/target/lab-env
src-tauri/target/lab-env/Scripts/python.exe -m pip install libtorrent==2.1.3
src-tauri/target/lab-env/Scripts/python.exe lab/compare.py
~~~

El script crea una semilla local de 16 MiB, alterna cinco veces cada motor por transporte y valida SHA-256. Sobrescribe lab/results.json. Los tiempos se expresan en milisegundos. Las 20 transferencias originales terminaron correctamente. La mediana total con librqbit fue de 425 ms por TCP y 592 ms por µTP. Con libtorrent fue de 796 y 1.015 ms respectivamente. El arranque, los distintos enlaces de lenguaje y el entorno local limitan la comparación. Se mantiene librqbit. Quedan por comparar redes externas, uso de recursos y recuperación antes de decidir cualquier migración.

Para comprobar la interfaz con datos simulados, instala playwright-core localmente sin cambiar las dependencias del producto y ejecuta lab/ui.cjs con Node.js y Edge disponible. El script usa el contenido compilado de dist.

Para medir la transferencia pública usa una carpeta de prueba dedicada y un .torrent oficial de Debian. El modo de reanudación autoriza la escritura sobre los parciales de esa carpeta. El ejemplo termina tras completar el archivo o al superar 90 minutos. Compara el hash con el SHA256SUMS publicado para la misma versión.

~~~powershell
src-tauri/target/release/examples/bench.exe src-tauri/target/debian.torrent src-tauri/target/lab/debian debian --resume
Get-FileHash src-tauri/target/lab/debian/*.iso -Algorithm SHA256
~~~

## Alcance pendiente

Quedan por validar el mapeo en routers físicos, la recuperación en redes diferentes, la prueba de 24 horas y la instalación sobre una biblioteca de usuario. Esta versión no incluye selección manual de adaptador Windows, MSE/PE, conexiones mediante hole punching, WebSeeds, un segundo motor integrado ni servicios remotos.

## Validación de la versión 0.3.0 en Windows x64

- Pasaron ocho pruebas de la aplicación y una de transferencia con dos transportes. El ensayo del controlador comprueba la ausencia inicial de pares, la persistencia de la pausa, el reinicio, la selección parcial, el archivo excluido y la retirada de la sesión. La prueba TCP usa un magnet y la de µTP usa un .torrent. Ambas comprueban el progreso al pausar y la reparación de contenido alterado.
- Se ejecutaron 17 rondas completas de ambas suites sin fallos durante algo más de dos minutos. Los datos están en [stability-results.csv](lab/stability-results.csv). Para repetir durante media hora, ejecuta en PowerShell 7 desde la raíz `./lab/stability.ps1 -Minutes 30`. Para 24 horas usa 1440. Cada ronda inicia procesos nuevos. Esta prueba complementa el ensayo continuo de la aplicación.
- El ensayo de Edge con datos simulados abrió las seis pestañas a 850 × 550 sin errores de JavaScript ni desbordamiento horizontal de los paneles. El cliente de escritorio usa WebView2 y requiere una comprobación independiente.
- [interop.py](lab/interop.py) se ejecuta con el mismo Python del laboratorio. Verificó 4 MiB mediante MSE/PE y una semilla HTTP de bucle local, con archivos idénticos. Estas dos capacidades pertenecen al laboratorio de libtorrent. El ensayo rechaza rutas distintas del único archivo sintético. No procesa enlaces externos.
- El almacenamiento del cliente para Windows usa archivos temporales ocultos dentro de la carpeta de destino para los fragmentos limítrofes de archivos excluidos. Windows los elimina al cerrar el último identificador. Al reiniciar puede hacer falta recuperar la pieza limítrofe.
- El instalador NSIS x64 sin firma pesa 5,69 MiB. SHA-256 de esta compilación `4D409251027DDB0BC92B6667857C2DE7E5043C7F25B80705A9D14C352E88BA01`.
- El ejecutable de pruebas de librqbit descargó el 100 % de Debian 13.8.0 amd64 netinst, 794.820.608 bytes, tras reabrir la descarga parcial. El SHA-256 coincidió con el archivo SHA256SUMS de Debian. Hash verificado 3770c7a54890f7574a68a8b402e553806a81d6bccfb379554caad3a9a857931e. La prueba se realizó con el motor en consola y dos ejecuciones, sin una sesión continua de 30 minutos.

## Licencia

Consulta la [auditoría de dependencias de Windows](THIRD_PARTY_LICENSES.md). Desde la versión 0.3.1, el instalador incluye los avisos y las fuentes MPL en la carpeta licenses.

El código propio de TorrentFlow se distribuye bajo [Apache License 2.0](LICENSE). Los componentes de terceros conservan sus licencias originales. Consulta los [avisos de atribución](NOTICE) y la [licencia de Inter](licenses/Inter-OFL.txt).
