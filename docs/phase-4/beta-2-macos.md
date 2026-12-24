# Aura 0.6.0 Beta 2 para Mac

Candidata local `0.6.0-beta.2`, con identificador `com.rubioh.ytmusic` y compilación `0.6.0b2`. La referencia es la [primera beta](releases.md), etiqueta `v0.6.0-beta.1`, commit `5c4548a`. La preparación de la candidata no publica otra versión ni sustituye la instalación.

## 4.2 · Interfaz

- Los menús de canción y de la barra se desplazan por dentro. Se pueden recorrer con las flechas y saltar a los extremos con Inicio y Fin. En la barra compacta, el título gana espacio y la salida de audio sigue en el menú.
- Las ventanas bajas usan cabeceras más cortas en búsqueda, descargas y escucha compartida. En los álbumes, un anillo indica el avance de una descarga. Las acciones de selección reservan espacio al pie de la lista.
- La biblioteca agrupa las herramientas junto al título en escritorio. Los nombres largos de artista pueden ocupar dos líneas y las acciones pasan debajo del retrato si falta altura.
- Ajustes usa el buscador superior. La categoría abierta aparece primero en los resultados y la nota musical devuelve el foco a la música. La previsualización se pliega en ventanas bajas. La importación manual de cookies se conserva en las opciones avanzadas de Cuenta.
- En la captura de la cola azul de prueba, el título activo pasó de `#4948DC` a `#FAF9FF` sobre el mismo fondo `#433378`. El contraste local pasó de 1,64 a 10,11, calculado con luminancia relativa. Es una medición puntual.

## 4.3 · Discover y Explore

La sección de escuchas recientes ofrece hasta siete canciones distintas cuando la columna comparte altura con dos filas de portadas. Si falta espacio se mantienen hasta cinco. La reproducción iniciada en la lista toma solo las canciones visibles y respeta el filtro de descargas.

Los artistas habituales se eligen según las escuchas recientes, la variedad y las repeticiones. Las suscripciones rellenan los huecos. La otra columna intenta combinar dos artistas conocidos y tres descubrimientos, respeta el orden del servicio y permite que un grupo cubra las vacantes del otro.

Explore mantiene las mezclas arriba y prioriza nuevos colaboradores de artistas conocidos. Consulta primero los retratos disponibles, reutiliza la caché y evita repetir la misma portada de una colaboración. Las iniciales sustituyen las imágenes que faltan. Se conserva el límite de una solicitud de retrato para el destacado.

## 4.4 · Reproducción

En la ventana de 760 × 480, la cola flotante muestra tres pistas completas con sus artistas. La traducción se atenúa junto al verso. La cápsula cambia las frases en el mismo sitio con sincronización por línea. Los tiempos por palabra, la navegación manual por la letra y la velocidad de audio se conservan.

## 4.5 · Consumo

Con las animaciones reducidas, la barra en reposo adapta el siguiente repintado a la duración, la velocidad, el ancho físico y el cambio de segundo cuando se muestra el reloj. Si el reloj no cabe, la barra solo calcula el avance de la línea de progreso. Mantiene el intervalo habitual del ecualizador. Las letras, el desplazamiento y la interacción pueden adelantar un repintado. La cápsula evita mantener la animación de desplazamiento entre versos que caben completos. No se han modificado el decodificador, el códec, la calidad de la fuente ni las credenciales.

### Resultado frente a la primera beta

La mayor diferencia se observa en la cápsula con letra. La mediana de CPU bajó un 35,4 %, la RAM bajó 4,02 MB y la potencia estimada del proceso bajó un 37,5 %. En las tres vistas de Discover la diferencia de CPU fue de entre el 24,6 % y el 29,1 %, con una sola comparación por vista. En el resto de los modos la variación de CPU fue de hasta 0,06 puntos de un núcleo. Con la cola a pantalla completa la memoria subió 1,59 MB. La muestra es demasiado pequeña para atribuir importancia a esas diferencias menores.

Cada celda se lee de la primera beta a la candidata. Cada par incluye una ejecución por versión. Se alternó la versión inicial por modo y ronda. En las vistas repetidas se usa la mediana de cada columna por versión. Las diferencias se calcularon antes del redondeo.

| Modo | Pares | RAM en MB | CPU de un núcleo | Potencia en mW | Despertares por segundo |
| --- | ---: | ---: | ---: | ---: | ---: |
| Cápsula con letra | 3 | 181,80 → 177,78 | 5,90 % → 3,81 % | 16,12 → 10,07 | 40,0 → 25,4 |
| Mini horizontal | 1 | 182,31 → 180,32 | 2,00 % → 2,05 % | 6,30 → 6,34 | 13,5 → 13,5 |
| Discover amplio | 1 | 217,34 → 216,52 | 4,47 % → 3,34 % | 12,09 → 8,96 | 21,2 → 17,1 |
| Discover con cola | 1 | 209,00 → 206,28 | 4,64 % → 3,29 % | 11,03 → 8,90 | 21,4 → 16,7 |
| Discover con letra | 1 | 208,85 → 209,03 | 4,53 % → 3,42 % | 10,73 → 8,73 | 20,8 → 18,0 |
| Descargas con cola a 760 × 480 | 3 | 187,07 → 186,70 | 4,48 % → 4,52 % | 10,60 → 10,72 | 21,5 → 21,6 |
| Pantalla completa con letra | 3 | 217,81 → 214,96 | 6,49 % → 6,50 % | 18,48 → 18,52 | 32,5 → 32,5 |
| Pantalla completa con cola | 1 | 214,60 → 216,19 | 3,75 % → 3,77 % | 9,22 → 9,13 | 21,4 → 21,0 |
| Pantalla completa con portada | 1 | 214,65 → 213,07 | 1,96 % → 1,97 % | 6,10 → 6,10 | 12,5 → 12,7 |
| Ventana oculta | 1 | 74,99 → 74,14 | 1,56 % → 1,59 % | 5,50 → 5,44 | 9,9 → 9,9 |

También se hicieron tres pares adicionales con pistas de ocho minutos en la ventana de 760 × 480. Antes de corregir el reloj oculto la candidata dibujaba 10,25 imágenes por segundo frente a las 9,8 de la primera beta. Tras el ajuste, ambas dibujaron 9,8 imágenes por segundo. En esta última comparación, la CPU pasó del 4,44 % al 4,48 %, la RAM de 198,31 a 196,68 MB y la potencia de 10,57 a 10,63 mW. Estas mediciones se conservaron por separado.

### Cómo interpretar las cifras

- Dos compilaciones de distribución para Apple Silicon en el mismo Mac, con cristal adaptativo, reproductor inmersivo y animaciones reducidas. Cada ejecución utilizó su propio perfil, audio local silenciado y portadas locales. Se esperaron 15 segundos antes de medir 25 segundos de reproducción estable. Las pistas de la tabla duraban tres minutos. Discover usó cinco entradas de historial en ambas versiones. La prueba visual de siete entradas se hizo aparte.
- Se midió el proceso de Aura una vez por segundo. La RAM es la mediana de la huella física en MB decimales. La CPU es la media de uso de un núcleo. Los despertares son interrupciones por segundo. La potencia se estima a partir de la variación del contador de energía del proceso de macOS durante la muestra.
- El Mac estaba conectado a la corriente. La prueba no mide autonomía, gasto total de pantalla y GPU, reproducción Premium por internet ni navegación continua. Con la pantalla bloqueada, el estado de visibilidad fue `unknown` en los dos lados de cada par gráfico y `hidden` en la prueba de ventana oculta. Conviene verificar el consumo durante una sesión normal de escucha con la pantalla activa.

## Validación

- Rust y Clippy con el archivo de dependencias bloqueado. Pasaron 1.894 pruebas, se omitieron las 54 marcadas como ignoradas y no hubo fallos. Persisten los avisos heredados de `souvlaki` y `block`.
- Nueve comprobaciones de firma y cinco de la herramienta de comparación. Se verificaron la versión del paquete de ensayo, el rechazo de una copia alterada y la restauración de la anterior en una carpeta temporal.
- Se revisaron 24 pares de capturas, desde la cápsula de 292 × 58 hasta Discover a 1920 × 1050. Las pruebas de páginas recorrieron 64 estados y otros 25 con títulos largos. Las pruebas del reproductor cubrieron otros 81 estados en once recorridos. Tras ajustar el reloj de la barra se repitieron los recorridos de cuadrícula, distribución y controles. Los perfiles de prueba no contienen cuentas reales. Explore y el catálogo público de artistas se comprobaron aparte sin iniciar sesión.
- La prueba de navegación con un identificador ficticio de artista abre la ruta correcta, pero el servicio devuelve una página vacía para ese identificador. Se comprobó el contenido tanto con artistas simulados como con un artista real del catálogo público.
- Se hicieron dos ciclos continuos, uno en desarrollo con la cápsula y otro con la copia de distribución y el mini horizontal. Cada ciclo registró 38 observaciones y seis cambios de pista, incluidos los controles finales. La mayor diferencia entre el avance de reproducción y el tiempo transcurrido entre dos observaciones fue de 41,6 ms y 52,8 ms respectivamente. No hubo interrupciones ni errores de reproducción. El verificador estricto terminó con 15 incidencias de visibilidad en cada ciclo, todas por falta de información de macOS.
- En el Mac bloqueado, AppKit a veces no notificó si la ventana estaba cubierta. En los recorridos individuales del mini, la comprobación de visibilidad de las dos variantes también quedó sin confirmar tras el bloqueo. Las capturas renderizadas, los controles de píxeles, los cambios de vista y el avance de la reproducción sí se comprobaron. En la primera pasada, con visibilidad informada, pasaron ambas variantes. Se descartaron y repitieron los recorridos con capturas negras.
- Con un perfil desechable y bloqueo simulado del Llavero se verificaron la restauración de cola, la reproducción local, la apertura de Cuenta y la persistencia del cierre de sesión pendiente. Quedan fuera de esta prueba la firma Apple Development, la instalación real y el acceso Premium en línea.

## Reproducción de las pruebas

Desde la raíz, usar directorios nuevos y sustituir `$base` por el ejecutable de distribución de la primera beta compilado en un árbol separado. Las pruebas del catálogo simulado requieren la compilación de desarrollo. Las comparaciones miden los dos ejecutables de distribución, uno cada vez. La [guía de pruebas del Mac](../phase-3/validacion-macos.md) describe cómo ensayar una sustitución temporal.

```zsh
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
python3 -B tools/phase3/test_aura_sign.py
python3 -B tools/phase4/test_compare.py
cargo build --locked
cargo build --release --locked
qa=$(mktemp -d)
dev=target/debug/ytm-rs
python3 -B tools/phase2/views.py "$dev" "$qa/pages" preferences menus compact artist browse discovery records offline actions shelves social
python3 -B tools/phase2/views.py "$dev" "$qa/long" artist browse records shelves --long
python3 -B tools/phase1/check.py "$dev" "$qa/player" grid cinema mini strip controls layout volume persist mini-next artists following --reduced --covers
python3 -B tools/phase1/verify.py "$qa/player"/{grid,cinema,mini,strip,controls,layout,volume,persist,mini-next,artists,following}
python3 -B tools/phase4/compare.py "$base" target/release/ytm-rs "$qa/paired" --seconds 25 --track-seconds 180
python3 -B tools/phase4/compare.py "$base" target/release/ytm-rs "$qa/repetition" --seconds 25 --track-seconds 180 --rounds 2 --modes mini compact full-quiet-lyrics
python3 -B tools/phase4/compare.py "$base" target/release/ytm-rs "$qa/longer" --seconds 25 --track-seconds 480 --rounds 3 --modes compact
sh macos/rubioh.sh "$dev" "$qa/debug" --test-adhoc
python3 -B tools/phase3/rehearse.py /Applications/Aura.app "$qa/debug/Aura.app" --simulate-lock
python3 -B tools/phase3/soak.py "$dev" "$qa/pill" --style pill --cycles 1
python3 -B tools/phase3/analyze.py "$qa/pill" "$qa/pill-analysis"
sh macos/rubioh.sh target/release/ytm-rs "$qa/package" --test-adhoc
python3 -B tools/phase3/rehearse.py /Applications/Aura.app "$qa/package/Aura.app"
python3 -B tools/phase3/soak.py "$qa/package/Aura.app/Contents/MacOS/ytm-rs" "$qa/cycle" --style strip --cycles 1
python3 -B tools/phase3/analyze.py "$qa/cycle" "$qa/analysis"
```

La medición estándar de la fase 1 mantiene sus requisitos de visibilidad. El modo opcional `--rendered` usado por la comparación comprueba la captura y la cadencia. Rechaza una ventana marcada como cubierta, una captura negra, una reproducción detenida y pares con distinta información de visibilidad. El valor `unknown` significa que el sistema no notificó la cobertura.
