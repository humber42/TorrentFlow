# Conectividad y diagnóstico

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

## Puertos y conexiones entrantes

Por defecto, TorrentFlow acepta conexiones entrantes, elige un puerto automáticamente y usa µTP. UPnP está desactivado. Configuración permite elegir un puerto entre 1024 y 65535 o 0 para asignación automática. Guarda, sal desde la bandeja y vuelve a abrir la aplicación para aplicar los cambios. Si falla la escucha, la pantalla muestra la causa y el motor intenta seguir con TCP saliente.

Probar conectividad actual abre una conexión local al puerto TCP en uso y comprueba DNS y TCP hacia www.debian.org:443. No comprueba el acceso entrante desde otra red. La apertura automática usa portmapper para solicitar puertos mediante PCP, NAT-PMP o UPnP. Comprueba los resultados de TCP y UDP en Configuración. Una respuesta del router no demuestra accesibilidad desde otra red. La aplicación no modifica reglas del firewall.

El panel distingue semillas conectadas y anunciadas. El detalle conserva hasta 500 identificadores temporales de pares por descarga y 100 fallos recientes. Los horarios de reintento son estimaciones según la espera programada. Los datos se reinician al reanudar la transferencia. PEX se negocia con pares compatibles en torrents públicos.

## Trackers y DHT

Pulsa el icono de actividad junto a la descarga o su nombre. La pantalla distingue la verificación inicial, búsqueda de pares, espera de datos y descarga. El número de nodos DHT corresponde a la sesión completa.

Cada fila agrupa las consultas por protocolo, servidor y puerto. Las semillas corresponden al máximo informado por un tracker. Un guion indica un dato desconocido. Los 100 errores más recientes de cada tarea se mantienen en memoria hasta reiniciar la transferencia o cerrar la app. Se omiten parámetros de URL y direcciones de pares.
