# Pruebas de TorrentFlow

Ejecuta los comandos desde la raíz del repositorio.

## Motor BitTorrent

La versión local de librqbit-tracker-comms 9.1.0 (Apache-2.0, https://github.com/ikatson/rqbit) en src-tauri/vendor/tracker añade un observador de respuestas HTTP y UDP, admite conteos HTTP opcionales y limita a 25 segundos la espera HTTP.

src-tauri/vendor/engine contiene librqbit 9.1.0 bajo Apache-2.0 con TLS nativo de Windows, consulta de disponibilidad de µTP y observación de conexiones, negociación y reintentos. Ambas bibliotecas locales proceden de https://github.com/ikatson/rqbit. Al actualizar, revisar los parches locales y repetir las pruebas TCP y µTP.

Para probar un torrent oficial de Linux en una carpeta temporal ejecuta

    cargo run --release --manifest-path src-tauri/Cargo.toml -p transfer-tests --example linux -- RUTA_AL_TORRENT

La prueba espera la inicialización y mide hasta dos minutos de transferencia. Se detiene al detectar bytes recibidos y verificados, y elimina los archivos de prueba. No valida la ISO completa.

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
- Se ejecutaron 17 rondas completas de ambas suites sin fallos durante algo más de dos minutos. Los datos están en [stability-results.csv](stability-results.csv). Para repetir durante media hora, ejecuta en PowerShell 7 desde la raíz `./lab/stability.ps1 -Minutes 30`. Para 24 horas usa 1440. Cada ronda inicia procesos nuevos. Esta prueba complementa el ensayo continuo de la aplicación.
- El ensayo de Edge con datos simulados abrió las seis pestañas a 850 × 550 sin errores de JavaScript ni desbordamiento horizontal de los paneles. El cliente de escritorio usa WebView2 y requiere una comprobación independiente.
- [interop.py](interop.py) se ejecuta con el mismo Python del laboratorio. Verificó 4 MiB mediante MSE/PE y una semilla HTTP de bucle local, con archivos idénticos. Estas dos capacidades pertenecen al laboratorio de libtorrent. El ensayo rechaza rutas distintas del único archivo sintético. No procesa enlaces externos.
- El almacenamiento del cliente para Windows usa archivos temporales ocultos dentro de la carpeta de destino para los fragmentos limítrofes de archivos excluidos. Windows los elimina al cerrar el último identificador. Al reiniciar puede hacer falta recuperar la pieza limítrofe.
- El instalador NSIS x64 sin firma pesa 5,69 MiB. SHA-256 de esta compilación `4D409251027DDB0BC92B6667857C2DE7E5043C7F25B80705A9D14C352E88BA01`.
- El ejecutable de pruebas de librqbit descargó el 100 % de Debian 13.8.0 amd64 netinst, 794.820.608 bytes, tras reabrir la descarga parcial. El SHA-256 coincidió con el archivo SHA256SUMS de Debian. Hash verificado 3770c7a54890f7574a68a8b402e553806a81d6bccfb379554caad3a9a857931e. La prueba se realizó con el motor en consola y dos ejecuciones, sin una sesión continua de 30 minutos.
