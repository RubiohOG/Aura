# YT Music by Rubioh para macOS

La [revisión Onda](onda.md) documenta los márgenes de 16 pt, las dos listas de artistas, el icono y las pruebas de la nueva versión. Los resultados siguientes corresponden a la versión anterior.

## Versión local de prueba · Ventana principal y modos experimentales

La ventana principal del fork usa Rust y egui. Mantiene el motor de audio, la cola y la conexión a YouTube Music de Aeri. En el primer inicio se abre Discover en modo oscuro. La aplicación se ha probado en Apple Silicon. La barra y los dos paneles toman el color de la carátula actual. El desenfoque se puede activar en Apariencia.

**Resultado de las pruebas.** Clippy y 1833 pruebas de Rust pasaron. También se verificaron 21 escenarios de la aplicación y se repitieron cinco con menos animación. Una fuente de Internet devolvió HTTP 403 al buscar una posición de una pista. El motor reanudó la reproducción con HLS. El detalle se encuentra en «Reproducción desde Internet y retomas».

**Ajuste recomendado para ahorrar CPU.** En **Settings → Appearance**, activa **Reduce playback animations**. En las tres vistas comparadas bajó el uso de CPU entre un 27 % y un 52 %. En Discover con tinte y cola se midieron 191,27 MB de memoria física y un 4,11 % de un núcleo. Se mantienen pendientes la prueba audible con batería y la prueba con tu cuenta.

### Cómo probarla

1. Abre `YT Music by Rubioh.app` en el Mac. La aplicación tiene firma ad hoc local. El paquete no está notarizado para distribución pública.
2. En Discover, abre una tarjeta de artista o elige una canción. Sin iniciar sesión aparecen recomendaciones públicas. Para usar la biblioteca y el historial de tu cuenta, entra con el botón **Sign in**.
3. Pulsa **L** para alternar entre letra y cola. Haz clic sobre un verso sincronizado para saltar a él. **Q** muestra u oculta la cola y **N** abre la vista ampliada. La carátula del panel derecho también abre esa vista.
4. Estrecha la ventana y vuelve a ampliarla. A 760 puntos puedes abrir la letra o la cola sobre el contenido y cerrarla con **Esc**. La ventana recupera la elección que hiciste con espacio suficiente.
5. En **Settings → Appearance**, ajusta **Cover color** entre el grafito neutro y el color completo. **Adaptive glass** activa el desenfoque de la barra. **Reduce playback animations** reduce la frecuencia de dibujo en páginas estáticas, en la ventana mini horizontal y en la letra por versos del modo inmersivo. **Immersive player** activa las pruebas de pantalla completa y del minirreproductor.
6. Con la opción inmersiva activa, abre **Settings → Mini player**. **Mini player lyrics** muestra el verso al ocultarse los controles. **Pill mini player** selecciona el formato ultracompacto de Aeri en OpenGL. Usa el botón del minirreproductor en la barra y el de ampliar para regresar.

**Perfiles independientes.** La copia de prueba utiliza `~/Library/Application Support/yt-music-by-rubioh` y el identificador `com.rubioh.ytmusic`. El perfil original queda en su ubicación anterior. No se copiaron cuentas, cookies, colas ni descargas personales. Las pruebas automáticas usan carpetas nuevas. Las funciones de red son las de un cliente no oficial y dependen de la respuesta de YouTube Music.

## Registro de cambios

### 0 · Referencia y cristal

- Base de Aeri en `a967719`. Se conservaron los binarios de referencia y se comprobó su identidad SHA-256 antes de comparar.
- El commit local `f52c2c1` incorpora los doce archivos de la fase 0 que estaban sin confirmar. Incluye la barra flotante, los modos de tinte, desenfoque continuo y adaptativo, la reutilización de la malla de reflejos, el recorte de las texturas OpenGL y las herramientas de medición. Los detalles históricos están en `docs/phase-0/`.
- La rama de desarrollo es `codex/phase-1-macos`. El primer ejecutable medido del rediseño corresponde a `ba469e1`. Los prototipos se incorporaron en `5eeb427`, el empaquetado en `9c2d57e` y el ajuste final de consumo en `2bb71e8`. Las pruebas y ajustes posteriores se indican más abajo. Todo el trabajo permanece en local.

### 1.1–1.3 · Distribución, navegación y reproducción

- `src/preset/rubioh.rs` configura el tema incluido en macOS. El preset Aeri abre con grafito y una barra flotante. Las páginas claras y otros temas conservan sus propios diseños. `YTM_RUBIOH=0` permite comparar la interfaz original con un directorio de datos de prueba.
- `src/ui/rubioh.rs`, `mod.rs` y `shell.rs` calculan el espacio de la navegación, el contenido y el panel. El estado guardado y la superposición temporal se mantienen separados. En una ventana amplia el panel aparece al iniciar la reproducción, salvo que lo hayas cerrado. Al reducir el ancho, primero se contrae la navegación, después se compacta el panel y por último queda disponible como superposición.
- El lateral incluye marca, accesos a Discover, Explorar, Biblioteca, favoritos, álbumes, artistas y Descargas cuando hay espacio. El listado de playlists y el acceso a Ajustes siguen disponibles. Los controles de búsqueda y ordenación de listas pasan a otra fila si no caben.
- El panel derecho muestra la carátula, canción, artista y favorito. La cola empieza a la vista en la siguiente aparición después de la pista actual. Se puede desplazar hacia arriba para volver a ver las anteriores. Mantiene las acciones originales de selección, movimiento y reproducción automática.
- Los reflejos de `glass_bar.rs` reutilizan los dos colores de la imagen en reproducción. La portada de un artista que aparece debajo de la barra no cambia esos colores. La falta de carátula devuelve el material al grafito. Cada lateral conserva una única malla mientras coinciden color y tamaño. El desenfoque real se reserva para la barra y vuelve al tinte si el renderizador no lo admite.

### 1.4 · Letra lateral

- `actions.rs` separa el estado del lateral de la pestaña ampliada. `playback.rs` comparte la fuente de letra escogida, el reloj del audio y la latencia.
- El panel calcula la línea activa por búsqueda binaria y dibuja solo las líneas visibles. Admite adelantar y retroceder, desplazarse manualmente entre versos, leer texto sin sincronía o iniciar una búsqueda de letra si falta. La línea activa cambia por verso. El karaoke por palabra se conserva en las vistas compatibles de Aeri.
- La vista oculta no solicita animaciones de letra. Las letras con marcas de tiempo se pueden pulsar. Se respeta el ajuste de sincronía del proveedor.

### 1.5 · Discover

- `src/ui/discover.rs` combina dos artistas, hasta cinco canciones distintas y seis novedades. Con espacio suficiente las canciones y novedades comparten fila. El botón **More music** da acceso a las secciones y filtros de Inicio. La vista resumida no solicita páginas adicionales por quedar espacio libre.
- A la izquierda se prioriza un artista escuchado recientemente y seguido. A la derecha se busca una recomendación diferente, preferiblemente ausente del historial reciente. Se usa el identificador del artista. Si solo hay uno, aparece una sola tarjeta. La selección usa el orden de YouTube Music y no calcula un supuesto recuento de escuchas.
- Las novedades conservan el orden del servicio dentro de cada grupo y dan prioridad a artistas afines. Se reutilizan las fotos disponibles. Si faltan, se puede presentar la carátula mientras llega la foto del artista.
- `src/backend.rs` y `src/ui/responses.rs` aíslan las solicitudes de historial y novedades de la carga de Biblioteca y Búsqueda. Cada petición tiene un plazo de 12 segundos. Se descartan respuestas de una generación de sesión anterior. Las cachés de Inicio y de la barra lateral se vinculan a la clave de cuenta y canal. Al cambiar de sesión se vacía la selección.
- Un historial remoto válido, incluso vacío, sustituye al respaldo. Ante un fallo, **On This Mac** identifica las escuchas de ese perfil y atenúa las canciones no descargadas. Las fuentes permanecen separadas. Mientras Discover está visible se reintenta el historial fallido al cabo de un minuto.
- `src/history.rs` lee el respaldo en el hilo de SQLite. Examina como máximo las cien entradas recientes de ese perfil y devuelve hasta veinte canciones distintas que cumplen el umbral de escucha de Aeri. La interfaz presenta hasta cinco. Se omite el respaldo al desactivar o borrar el registro, si falta la clave de perfil o si está activo el filtro de contenido explícito. El formato local heredado no conserva ese indicador.

### 1.6 · Resto de la ventana y distribución para Mac

- La navegación, el buscador, la tipografía, las filas, los menús, las tarjetas, los filtros, el reproductor y el panel lateral son compartidos. Se mantienen los cuerpos y acciones propios de Búsqueda, artistas, álbumes, listas, géneros, novedades, Explorar, las nueve pestañas de Biblioteca, Transfer, Jam y Ajustes. La composición personalizada se concentra en Discover y la estructura de la ventana.
- Todos los textos nuevos de la interfaz se incorporan a `locales/en-US/interface.ftl` mediante `tr!`. Los controles tienen nombre accesible y las vistas personalizadas conservan indicación de foco.
- El identificador de la ventana y el perfil son independientes. Se desactiva la actualización automática de Aeri en esta variante para evitar que sustituya el fork. `macos/rubioh.sh` crea un paquete con la licencia GPL, firma local, nombre y un icono de nota musical dibujado por `macos/rubioh-icon.swift` en las resoluciones del Dock.

### 2 y 3 · Prototipos opcionales de reproducción

- En pantalla completa, **Immersive player** reserva espacio para la barra y atenúa el fondo de carátula. La cabecera y la barra se ocultan a los 2,5 segundos de inactividad. El contenido permanece estable al cambiar de visibilidad. El teclado y el movimiento del puntero recuperan los controles. Se respeta el arrastre de progreso. El vídeo y las ventanas de menos de 560 puntos de alto conservan el reproductor propio de Aeri.
- En el minirreproductor, el modo inmersivo comparte los colores de la carátula con la barra. En formato horizontal, los controles se ocultan tras la inactividad y se puede mostrar el verso sincronizado en ese espacio. La variante ultracompacta conserva el anillo de progreso, la letra y la expansión de Aeri. El minirreproductor utiliza la misma sesión de reproducción.
- Se corrigió un fallo en `src/ui/pointer_hide.rs`. El minirreproductor salía de la función de dibujo antes de limpiar la última señal de movimiento del puntero. Los controles horizontales podían quedar visibles indefinidamente. El estado se actualiza al recibir cada fotograma. Una prueba unitaria simula dos entradas consecutivas y otra examina las capturas para comprobar que el botón de pausa da paso al verso.
- Estas opciones son experimentales. Se puede volver a la experiencia anterior desde Apariencia.
- Tras medir los modos por separado, amplié **Reduce playback animations**. La página estática y el mini horizontal apuntan a unos 10 FPS. Con el modo inmersivo y letra por versos se solicitan fotogramas cada 33 ms en lugar de 16. La opción de refresco completo de letras tiene prioridad. Se respeta la cadencia original al desplazarse, al arrastrar la posición, con vídeo o con sincronía por palabra. El motor y el reloj de audio permanecen intactos.

## Verificación en este Mac

Las pruebas se realizaron en un Mac con Apple M5 Pro, 24 GB de memoria y el renderizador OpenGL de Apple. El equipo estaba conectado a la corriente. La música de prueba eran archivos locales de ocho minutos. Trabajé con volumen cero en perfiles de prueba y conservé el volumen del sistema.

### Compilación y entrega

- Pasaron `cargo clippy --locked --all-targets -- -D warnings` y `cargo test --locked`. En la última ejecución se superaron **1833 pruebas**, con **0 fallos** y **53 omitidas**. Quedaron avisos de configuración de la dependencia local `souvlaki` y de compatibilidad futura de `block 0.1.6`.
- `cargo build --release --locked` produjo un ejecutable arm64 para Apple Silicon. Se verificaron la lista de propiedades y la firma con `codesign --verify --deep --strict`, antes y después de comprimir con `ditto`. El ejecutable del archivo descomprimido coincidía byte a byte con el entregado.
- No se instaló sobre Aeri, no se cambió su perfil y no se publicó en GitHub. La firma ad hoc sirve para desarrollo local. La versión de prueba carece de firma Developer ID y de notarización de Apple.

### Casos de regresión

**Se superaron los 21 escenarios funcionales con 124 estados capturados.** Con menos animación se repitieron cinco escenarios y se registraron otros 38 estados, incluida la ocultación de controles, la letra a pantalla completa y el cambio de canción en el mini. Se repitió la prueba de pantalla completa original porque una captura inicial precedió a la transición de la ventana. En el segundo intento se registraron los tres modos previstos. El análisis del motor identificó una recuperación de red en el caso `continuity`. El conjunto de comprobaciones está en `tools/phase1/`, commit `4a94b74`. Contiene el generador de carátulas, el controlador de la aplicación, la verificación de estados y zonas de imagen, el medidor por modo y el registrador para batería. Las carpetas de datos de cada escenario se crean por separado. La consulta de las bases de datos del ensayo no detectó nuevas escuchas registradas.

| Área | Comprobación realizada | Alcance |
|---|---|---|
| Inicio | Perfil nuevo, Discover público, disposición al comenzar a reproducir, primera carga con tinte | El catálogo público varía con la sesión |
| Cola | Se conserva la aparición actual al mover una canción repetida. Se prueban pausa, siguiente, arrastre de progreso, aleatorio, repetición y volumen | El reordenamiento de repetidas es una prueba de Rust. El resto usa entradas de interfaz |
| Diseño adaptable | Ventanas de 1240 × 780, 1200 × 780, 900 × 650 y 760 × 480. La superposición no modifica la preferencia del panel fijo | Esc cancela la selección antes de cerrar el panel |
| Persistencia | Se cierra y abre el mismo perfil tras alterar el panel estrecho | Se mantienen la letra, el cristal y el tinte del 50 % |
| Letra | Sincronía por verso, avance y retroceso, texto sin tiempos y ausencia de letra | La prueba de sincronía usa marcas generadas y el reloj de reproducción |
| Color y recorte | Portadas fría, cálida y ausente, título largo, desplazamiento y cambio de panel | El trazado de OpenGL confirma 1240 × 224 para la barra en 1240 × 780 |
| Navegación | Búsqueda con las letras de los atajos, desplazamiento, ampliación y vuelta | Se conservan 419,6 puntos antes y después, con tolerancia de tres puntos |
| Discover | Artista conocido y recomendación distinta, eliminación de duplicados, contenido explícito y respuesta antigua | Se combinan pruebas de Rust, contenido público y un conjunto de datos estable |
| Respaldo | SQLite con cuentas y canales distintos, borrado del historial, lista local de cinco canciones | El ensayo de interfaz inyecta la lista preparada. No reproduce una caída real de una cuenta autenticada |
| Segundo plano | Minimización de dos segundos y de más de un minuto | La carátula y la letra regresaron. El reloj pasó de 7,14 a 77,11 s entre las dos restauraciones |

La prueba de navegación recorre Inicio, Búsqueda, álbum, artista, lista, Explorar, novedades, género, las nueve pestañas de Biblioteca, Transfer, Jam y Ajustes. Se comprueba el destino y la reproducción en curso. Las páginas que requieren una cuenta se observan sin iniciar sesión. No se crearon listas ni se cambiaron favoritos. Tampoco se iniciaron transferencias.

### Comparación de referencia

Se alternaron Aeri, el cristal optimizado de la fase 0 y la primera ventana con cola de la fase 1 (`ba469e1`). Las dos primeras versiones no tenían el panel nuevo. Se utilizó Descargas, la misma pista y una sola instancia. Cada versión se midió tres veces durante 120 segundos, tras 15 segundos de preparación. Una primera muestra del rediseño coincidió con el final de una compilación y se repitió. Se conserva con `use=0` en el CSV para poder auditar la exclusión.

Cada celda indica **mediana (mínimo–máximo)** de las tres ejecuciones. La memoria es la huella física en MB decimales. La CPU se expresa en porcentaje de un núcleo. Los mW proceden del contador de energía de CPU del proceso. Los FPS indican la cadencia de dibujo observada. Las activaciones por segundo proceden del contador del muestreador.

| Versión | MB | CPU % | CPU mW | FPS | Activaciones/s |
|---|---:|---:|---:|---:|---:|
| Aeri | 192,30 (191,91–194,02) | 7,52 (7,40–7,65) | 31,10 (30,29–31,29) | 28,80 (28,80–28,80) | 44,50 (44,40–44,70) |
| Cristal de fase 0 | 193,81 (192,91–199,33) | 7,77 (7,49–8,06) | 32,44 (31,30–34,05) | 28,80 (28,80–28,80) | 44,50 (44,00–44,60) |
| Fase 1 con cola | 196,92 (186,86–197,99) | 8,43 (7,88–8,54) | 33,78 (33,27–36,60) | 28,80 (28,80–28,80) | 44,30 (44,10–44,50) |

El rediseño inicial con cola utilizó 4,62 MB más y 0,91 puntos porcentuales adicionales de un núcleo respecto a Aeri. La cadencia observada coincidió. En el ZIP final se midieron otros ajustes con un guion distinto. Para comparar opciones se deben usar las parejas de la misma serie.

### Reproducción desde Internet y retomas

Se probó el ZIP descomprimido en una sesión pública sin cookies privadas. Al elegir una recomendación, la cola de 20 pistas de prueba dio paso a cinco resultados del servicio. El proveedor entregó tiempos por palabra. El lateral resalta versos completos. Abrir la ficha del artista mantuvo la reproducción. La primera sesión terminó sin interrupciones registradas.

**Interrupción recuperada en la prueba de salto.** En otra sesión, una fuente devolvió HTTP 403. Al arrastrar la barra, el motor registró una interrupción en el segundo 181,95. En el siguiente segundo del registro eligió HLS y reanudó la pista. Los dos controles posteriores marcaron 192,38 y 197,35 segundos. Tras pasar a la segunda canción, dos lecturas separadas por 64 segundos marcaron 10,69 y 74,65 segundos. Se verificó la recuperación. El registro confirma que sí hubo una interrupción. Los archivos `transport.json` registran estos incidentes por separado de las comprobaciones del reloj. Solo una escucha con volumen permite descartar silencios breves, distorsión o chasquidos.

El ensayo local alcanzó el segundo 232,8 al arrastrar. La traza de cristal de la ventana mostró 14 actualizaciones del fondo y 362 reutilizaciones de la textura. El ensayo también incluye fotogramas de desplazamiento en vivo. Las entradas inyectadas fuerzan redibujados, de modo que estos recuentos se utilizan para comprobar el funcionamiento de la caché y se excluyen de la comparación energética.

### Pantalla completa y minirreproductor

- La suite mantiene la vista original como referencia. El modo opcional prueba carátula sola, letra, cola, desaparición de los controles y su regreso al mover el puntero. `YTM_FAKE_FULLSCREEN` permite probar la composición en una ventana de 1240 × 780. Quedan fuera las transiciones nativas de Spaces, los botones del marco de macOS y la fluidez en una pantalla externa.
- En la ventana horizontal de 400 × 112 se verificó la transición de los botones al verso. En el formato compacto de 292 × 58 se cambió de pista y se recuperó la ventana de 1240 puntos con la segunda carátula y la letra seleccionada. La prueba registra los fotogramas de transición para evitar leer el estado antes de que el cambio haya finalizado.
- Los iconos y las carátulas abstractas de prueba se generan localmente. Las capturas son de la interfaz en ejecución. La prueba de Internet usa contenido público distinto según la sesión. Se excluyeron del archivo de evidencias sus capturas de letra, los registros del motor, las bases de datos y los perfiles completos.

### Exploración por modo antes del último ajuste

En la revisión `4a94b74` se probaron 17 situaciones durante **25 segundos por caso**, después de 15 segundos de preparación. Las cifras siguientes sirven para localizar las vistas con más trabajo gráfico. No se deben comparar directamente con las mediciones de 120 segundos. En una ejecución de la ventana con cola la huella bajó de 221,38 a 196,92 MB durante el primer minuto. La raya en FPS indica que no hubo una serie periódica de fotogramas para calcular una mediana.

Se utilizaron las mismas descargas, carátulas y marcas por verso. En Discover se fijaron los datos de las dos tarjetas y las novedades. Excepto en la variante marcada como tinte, se activó el cristal de la barra. La vista completa estaba simulada en 1240 × 780. Las capturas previas al muestreo se registraron durante el calentamiento. En las vistas cubiertas y minimizadas primero se abrió la ventana principal. El inicio oculto comienza directamente en segundo plano.

| Vista | MB | CPU % | CPU mW | FPS | Activaciones/s |
|---|---:|---:|---:|---:|---:|
| Descargas con cola | 212,78 | 8,41 | 40,05 | 29,10 | 43,60 |
| Descargas con menos animación | 216,50 | 4,23 | 16,64 | 9,80 | 21,40 |
| Descargas sin panel | 217,99 | 7,79 | 38,22 | 28,90 | 43,30 |
| Descargas con letra | 215,25 | 8,62 | 35,41 | 28,90 | 42,90 |
| Discover con tinte y cola | 219,42 | 3,94 | 17,45 | 9,80 | 21,40 |
| Discover con cristal y cola | 220,10 | 4,27 | 16,89 | 9,80 | 21,70 |
| Discover con cristal y letra | 218,86 | 4,12 | 16,50 | 9,80 | 21,40 |
| 760 × 480 con cola | 198,61 | 8,35 | 34,74 | 28,90 | 44,50 |
| 760 × 480 con letra | 197,38 | 8,29 | 31,62 | 28,85 | 43,30 |
| Pantalla completa con carátula | 224,94 | 6,27 | 23,86 | 28,80 | 43,20 |
| Pantalla completa con letra | 230,10 | 11,10 | 69,73 | 56,35 | 75,20 |
| Pantalla completa con cola | 227,74 | 7,27 | 28,11 | 28,80 | 43,00 |
| Mini ultracompacto | 105,84 | 2,02 | 8,74 | 28,90 | 38,80 |
| Mini horizontal | 188,86 | 5,56 | 22,21 | 28,80 | 43,90 |
| Ventana minimizada | 116,00 | 1,20 | 7,16 | — | 10,30 |
| Inicio oculto | 90,03 | 1,24 | 6,93 | — | 10,20 |
| Ventana cubierta | 121,46 | 1,31 | 7,10 | — | 10,20 |

La letra a pantalla completa solicitaba un fotograma cada 16 ms. Dibujó 56,35 FPS y registró 69,73 mW de CPU frente a 28,8 FPS y 28,11 mW con la cola. Esta observación motivó el ajuste opcional de `2bb71e8`. El mini horizontal también mantenía la cadencia completa una vez ocultos los controles.

El arranque merece una medición aparte. En los primeros doce segundos del mini ultracompacto se observaron hasta 208,04 MB, antes de bajar a una mediana de 105,84 MB en la ventana de muestreo. El ensayo abre primero Descargas y cambia al mini. El pico incluye ese recorrido. En Discover con tinte se observaron 219,65 MB de pico inicial y con cristal 220,40 MB. Las muestras por segundo de la preparación están separadas de las de reproducción estable.

### Comparación del ajuste de animaciones en la aplicación entregada

En el ejecutable extraído del ZIP se alternaron nueve configuraciones en tres rondas de 120 segundos por vista. La primera sesión de cada ronda rota para no arrancar siempre en el mismo orden. Las cifras representan la mediana y el rango entre ejecuciones. En las parejas de Descargas, pantalla completa y mini horizontal solo cambia **Reduce playback animations**. En Discover se compara el acabado de la barra y el panel con datos fijos. En la letra se usa sincronía por versos. Las canciones con sincronía por palabra conservan la frecuencia previa.

| Vista | MB | CPU % | CPU mW | FPS | Activaciones/s |
|---|---:|---:|---:|---:|---:|
| Letra inmersiva con menos animación | 198,10 (194,81–198,29) | 7,96 (7,91–8,04) | 35,93 (34,64–36,16) | 28,90 (28,80–28,90) | 43,50 (43,40–43,70) |
| Pantalla completa con letra | 196,43 (195,45–199,02) | 10,95 (10,76–10,98) | 70,56 (69,62–72,97) | 56,50 (56,40–56,50) | 75,90 (75,80–76,40) |
| Mini horizontal con menos animación | 191,48 (189,94–194,23) | 2,84 (2,84–2,86) | 11,78 (11,32–11,79) | 9,80 (9,80–9,80) | 21,80 (21,80–21,90) |
| Mini horizontal | 191,55 (190,78–192,27) | 5,77 (5,76–5,78) | 20,58 (20,39–20,63) | 28,80 (28,80–28,80) | 44,40 (44,20–44,60) |
| Descargas con menos animación | 187,14 (186,71–195,35) | 4,18 (4,13–4,20) | 16,10 (16,03–16,38) | 9,80 (9,80–9,80) | 21,80 (21,80–21,90) |
| Descargas con cola | 187,22 (187,06–191,53) | 8,78 (8,72–8,84) | 36,04 (35,09–36,54) | 28,90 (28,90–28,90) | 44,10 (44,00–44,10) |
| Discover con tinte y cola | 191,27 (190,92–192,48) | 4,11 (4,05–4,13) | 16,12 (16,02–16,13) | 9,80 (9,80–9,80) | 21,80 (21,70–22,00) |
| Discover con cristal y cola | 187,78 (187,55–191,86) | 4,20 (4,19–4,23) | 16,42 (16,20–16,52) | 9,80 (9,80–9,80) | 21,90 (21,80–21,90) |
| Discover con cristal y letra | 187,45 (187,15–187,65) | 4,14 (4,12–4,14) | 15,94 (15,81–16,14) | 9,80 (9,80–9,80) | 22,00 (21,80–22,00) |

**Qué aporta reducir las animaciones.** Los porcentajes siguientes comparan las medianas de cada pareja. El cálculo usa los valores sin redondear del CSV.

| Vista en reposo durante la reproducción | Reducción relativa de CPU | Reducción de potencia de CPU | Huella con el ajuste frente a la habitual |
|---|---:|---:|---:|
| Descargas con cola | 52,4 % | 55,3 % | −0,08 MB |
| Mini horizontal | 50,8 % | 42,8 % | −0,07 MB |
| Pantalla completa con letra por versos | 27,3 % | 49,1 % | +1,67 MB |

Los rangos de CPU de cada pareja están separados en las tres rondas. Los de memoria se solapan. El beneficio observado es dibujar menos veces y despertar menos al proceso. El coste visual es una animación menos fluida en reposo, especialmente en el avance del indicador de reproducción. Recomiendo activar la opción si prima el consumo. Se mantiene desactivada de fábrica para poder comparar en este Mac antes de fijar la preferencia.

**Cristal en Discover.** En las tres rondas, la barra con cristal usó algo más de CPU que el tinte. Las medianas de potencia fueron 16,42 y 16,12 mW, respectivamente. La diferencia de huella cambió de signo entre rondas. No hay evidencia de un ahorro energético atribuible al desenfoque. La vista estática ya dibuja a unos 10 FPS aunque el ajuste de reducción esté desactivado cuando solo cambian la posición y el tiempo.

Los 27 ensayos largos finalizaron sin interrupciones registradas por el motor local. El coste de la red, una biblioteca personal grande y la pantalla de un portátil pueden cambiar el resultado. No hay una medición equivalente de Chrome ni de Electron en esta serie. Tampoco se pueden convertir los mW de CPU en un porcentaje de batería ahorrado.

## Revisión y prioridades

- **Rendimiento.** El mini ultracompacto empezó con 208 MB y se estabilizó pronto alrededor de 106 MB en la exploración corta. El horizontal mantuvo una huella próxima a la ventana principal. Priorizaría medir si al reducirla quedan en memoria texturas de la carátula grande o de la página anterior. Habría que comprobar también el coste de recuperarlas al ampliar. En `src/ui/discover.rs` se puede reutilizar la malla de sombra de cada artista cuando coinciden dimensiones, en lugar de crear vértices en cada dibujo. Conviene comparar también los saltos entre pistas y el tiempo hasta que se muestra una imagen, además de la memoria en reposo.
- **Personalización.** Añadir controles independientes para la intensidad de los reflejos en la barra y los laterales, tamaño de letra lateral y número de versos visibles. Un selector de secciones permitiría ordenar Discover y ocultar la fila de escuchas en un Mac compartido. El ajuste debería conservarse por perfil y respetar los filtros y el borrado del historial.
- **Autonomía.** Evaluar un ajuste opcional que siga el modo de bajo consumo de macOS. Puede aplicar una cadencia menor a las vistas estáticas y usar solo tinte al funcionar con batería. Se debe comparar con los ajustes manuales, medir la actividad de la GPU y comprobar por separado el audio y el desplazamiento del texto.
- **Fiabilidad.** Ampliar las pruebas con una cuenta iniciada, cambios de canal, pérdida y recuperación de Internet y búsquedas mientras se actualiza Discover. Ante fallos de reproducción interesa conservar un diagnóstico local de la fuente y el tiempo de recuperación sin almacenar direcciones temporales de audio, búsquedas ni credenciales.

### Alcance pendiente

El Mac seguía conectado a la corriente. La validación audible con batería en ventana principal, pantalla completa y mini sigue abierta. No se alteraron los ajustes de energía ni el volumen del sistema. Quedan pendientes el cambio real entre cuentas, la sesión prolongada con biblioteca personal, la interacción con los botones nativos de macOS y una evaluación con VoiceOver. El cristal adaptativo y los modos inmersivos se conservan como opciones experimentales. El cierre formal de la fase 1 depende del ensayo con batería.

## Reproducción de las pruebas

Ejecuta estos comandos desde la raíz del proyecto con Rust, las herramientas de desarrollo de macOS, Python 3 y FFmpeg disponibles. Las carpetas de destino deben ser nuevas para mantener separadas las mediciones.

```sh
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
macos/rubioh.sh target/release/ytm-rs target/rubioh-mac
python3 -B tools/phase1/check.py target/release/ytm-rs target/window-probes \
  fresh home layout discover sample local navigation routes narrow controls volume \
  persist glass cinema full mini mini-next strip restore stream continuity --covers
python3 -B tools/phase1/check.py target/release/ytm-rs target/reduced-probes strip cinema controls discover mini-next --covers --reduced
python3 -B tools/phase1/verify.py target/reduced-probes/{strip,cinema,controls,discover,mini-next}
python3 -B tools/phase1/verify.py target/window-probes/{fresh,home,layout,discover,sample,local,navigation,routes,narrow,controls,volume,persist,glass,cinema,full,mini,mini-next,strip,restore,stream,continuity}
```

`tools/phase1/check.py` monta archivos AAC locales, carátulas servidas por bucle local, un perfil temporal por escenario y una letra original de prueba. En el ensayo del deslizador usa una pista de silencio digital. `YTM_BACKGROUND` desactiva el registro de escuchas. `YTM_MUTE` arranca con volumen cero en la aplicación. La prueba de sesión pública utiliza la conexión real de YouTube Music sin importar una sesión privada. Los casos `stream` y `continuity` necesitan cinco recomendaciones disponibles en Discover. La prueba `routes` utiliza destinos públicos y puede requerir repetir la carga si el catálogo cambia. La batería de pruebas no importa una cuenta ni modifica las preferencias del sistema.

La opción `--covers` compila `tools/phase1/covers.swift` y genera ocho ilustraciones locales de prueba. El medidor conserva las carátulas usadas en la fase 0 para mantener comparables las series. La prueba `strip` comprueba que desaparece el disco del botón de pausa y aparece texto en la misma franja. La prueba `cinema` analiza la presencia de los controles en las zonas superior e inferior. Ambas decodifican los fotogramas con FFmpeg.

Las capturas proceden del búfer de imagen de la aplicación mediante `YTM_SCRIPT`. Los controles nativos, las sombras de macOS y los menús del sistema quedan fuera de ese búfer. Las sondas recogen estado del reproductor, tiempos, panel, modo y ruta sin registrar los nombres de las canciones ni las consultas de la cuenta. Las pruebas de navegación programática ejercitan el destino sin acreditar cada gesto físico del ratón.

```sh
python3 -B tools/phase0/bench.py target/release/ytm-rs target/series compare \
  --reference "$AERI_ORIGINAL" --previous "$CRISTAL_FASE_0"
python3 -B tools/phase1/measure.py target/release/ytm-rs target/modes \
  downloads quiet closed lyrics discover-tint discover-glass discover-lyrics \
  compact compact-lyrics full-art full-lyrics full-queue mini strip minimized hidden covered --rounds 1 --seconds 25
python3 -B tools/phase1/measure.py target/release/ytm-rs target/repeats \
  full-quiet-lyrics full-lyrics strip-quiet strip quiet downloads discover-tint discover-glass discover-lyrics
```

Las variables `AERI_ORIGINAL` y `CRISTAL_FASE_0` deben apuntar a los ejecutables de las revisiones `a967719` y `f52c2c1` compilados con las mismas opciones. La comparación histórica de fase 1 utilizó el ejecutable de `ba469e1` como tercer candidato. El comparador de fase 0 rota el orden de los tres ejecutables. En ese script `previous` es el cristal optimizado de la fase 0 y `adaptive` es la nueva ventana con cristal. El medidor de fase 1 mide un único proceso por escenario, conserva por separado el arranque y deja de inyectar eventos antes del muestreo. Sus valores predeterminados son tres rondas de 120 segundos por situación con 15 segundos de preparación. `--rounds` y `--seconds` permiten una comprobación corta.

Para la pérdida de foco, el reproductor arranca sin solicitarlo con `YTM_BACKGROUND`. La prueba `covered` utiliza `tools/phase1/cover.m`. La ventana opaca solo se crea sobre la instancia de prueba si coinciden su PID y su tamaño y como máximo quedan 42 puntos sobre cada monitor. No pide foco y deja pasar los clics. La prueba `minimized` minimiza después de comenzar la reproducción. En `hidden` se arranca directamente en segundo plano.

### Prueba pendiente con batería

`tools/phase1/battery.py` identifica una única copia del paquete ya en reproducción y comprueba la fuente de alimentación cada diez segundos. No cambia el volumen, el brillo ni la fuente de alimentación. Guarda las muestras sin el identificador de hardware y cancela el ensayo si se conecta a la red eléctrica.

```sh
python3 -B tools/phase1/battery.py main target/battery-main
python3 -B tools/phase1/battery.py full target/battery-full
python3 -B tools/phase1/battery.py mini target/battery-mini
```

Para una comparación válida hay que conservar canción, brillo, dispositivo de salida, conexión y volumen, alternar el orden de las variantes y comprobar la reproducción audible en cada modo. El informe de batería distingue cortes de audio y tirones visuales. Los contadores del proceso no permiten estimar horas de autonomía ni cubren toda la GPU. Las sesiones cortas conectadas a corriente solo sirven para comparar el comportamiento del proceso.

## Archivos de entrega

| Archivo | Contenido |
|---|---|
| `YT-Music-by-Rubioh-macOS.zip` | Aplicación para Apple Silicon. Contiene su icono, la licencia GPL y la firma de desarrollo local |
| `YT-Music-by-Rubioh-Desarrollo.md` | Copia de este registro, conservado en `docs/phase-1/README.md` |
| `YT-Music-by-Rubioh-Codigo.zip` | Código fuente de la rama local, incluidas las herramientas de pruebas y el empaquetado |
| `YT-Music-by-Rubioh-Completo.patch` | Cambios acumulados desde `a967719`, incluida la fase 0 |
| `YT-Music-by-Rubioh-Pruebas.zip` | Estados de las pruebas, capturas seleccionadas, conteos de errores de fuente, verificaciones y muestras de rendimiento |
| `YT-Music-by-Rubioh-SHA256.txt` | Sumas de comprobación de los archivos principales |

Las mediciones se separan en `series` para la comparación de versiones, `modes` para las muestras de 25 segundos y `repeats` para las rondas largas sobre el ejecutable final. Los FPS proceden del registro periódico del motor. El CSV `frames.csv` incluye los intervalos iniciales. Para el resumen se descartan los primeros tres intervalos de cinco segundos. No se asigna un valor de cero a la cadencia si no hay muestras.

**Trazabilidad.** El SHA-256 del ZIP de la aplicación es `b7b7b44bb0e99edd588a5570f44bd9746eac7b3558983ef3540499be461adf5a`. El código de la aplicación corresponde a `2bb71e8`. El registro independiente de incidencias del motor se incorporó a las herramientas de prueba en `81f7786`.
