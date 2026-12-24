# Memoria de las portadas en macOS

## Qué cambia

La versión anterior descodificaba cada JPEG en RGB, generaba una copia en RGBA y
construía otra imagen con los píxeles de la interfaz. Como las portadas se cargan
en paralelo, las copias temporales de distintas canciones podían coexistir.

En macOS, el cargador de portadas ahora lee los JPEG RGB directamente en la memoria
de la imagen final. Expande los píxeles de tres a cuatro canales desde el final del
búfer, con alfa opaco. Esto permite reutilizar el espacio sin sobrescribir datos
pendientes de lectura. Para un JPEG RGB de 1024 × 1024 se evitan dos copias
intermedias que sumaban 7 MiB. La imagen para la interfaz sigue ocupando 4 MiB.
El descodificador puede necesitar memoria de trabajo adicional.

- Se usa el mismo descodificador y se conservan las dimensiones, el recorte, los
  colores, el cristal y los límites de la caché. Los JPEG rotados o en escala de
  grises, los demás formatos y los fallos siguen la ruta original.
- La carga continúa en segundo plano. Al subir una textura se suelta la imagen
  descodificada. Si una fila desaparece antes de subirla, el cargador descarta su
  resultado después de cinco segundos sin peticiones, en la siguiente pasada de
  la interfaz. Esta limpieza no elimina las texturas ya disponibles.
- Se mantienen los presupuestos de 64 MiB para la ventana principal y 8 MiB en
  la limpieza del mini. Recortarlos podría causar nuevas cargas al volver atrás.
  Tampoco se ha cambiado el motor de audio.

## Diagnóstico

Con ocho portadas de 1024 píxeles, la caché de texturas de la versión anterior
mantuvo 32 MiB al alternar entre la lista, la letra, la cola y la portada. Las
texturas adicionales de la letra se liberaron al salir de la vista. En un
recorrido de diagnóstico, `vmmap -summary` registró 91,7 MiB de bloques grandes
vacíos todavía residentes. Bajaron a 11,7 MiB sin vaciar la caché. Una prueba
temporal con `malloc_zone_pressure_relief` devolvió cero bytes dos veces y se
descartó. El momento en que macOS recupera memoria libre varía entre ejecuciones.

## Comparación reproducible

```sh
python3 -B tools/phase2/covers.py "$REF" "$NEW" "$OUT_1024" --large
python3 -B tools/phase2/covers.py "$REF" "$NEW" "$OUT_512"
```

`REF` es el ejecutable de la entrega de pantalla completa y `NEW` el de esta entrega.
Los directorios de resultados deben ser nuevos. El banco genera ocho JPEG y un
audio local silenciado. En cada tamaño se hacen tres rondas por versión, alternando
cuál empieza. Cada proceso se observa durante 40 segundos con muestras cada 100 ms.

Se comprueban reproducción, resolución de la ventana, ausencia de oclusión, portada
y las tres opciones de reproducción. La ventana de prueba de 1240 × 780 pt deja
40 pt visibles según AppKit. El recorrido abre el reproductor ampliado, pasa por
letra, cola y portada y vuelve a Descargas. Las capturas, iguales en número para
ambas versiones, también pueden generar asignaciones temporales.

La huella física se expresa en MB decimales. Para cada ejecución se registra el
máximo observado y la mediana de las muestras entre 3 y 4,8 s, entre 15 y 19,9 s
y en los últimos 5 s. Se compara la mediana de esas métricas en las tres rondas.
El tiempo hasta tener las ocho texturas incluye el arranque y se observa con una
resolución aproximada de 100 ms. Es una referencia de carga, no una medición de
latencia de la red ni del instante de presentación en la pantalla física.

## Resultados en Apple Silicon

Cada celda muestra la mediana anterior y la nueva, en ese orden. Las diferencias
se han calculado antes de redondear.

| Ocho portadas | Pico en 40 s | Con portadas cargadas | Al volver a Descargas | Últimos 5 s |
| --- | ---: | ---: | ---: | ---: |
| 1024 × 1024 | 340,2 → 282,4 MB | 327,1 → 266,1 MB | 339,3 → 282,0 MB | 239,3 → 235,1 MB |
| 512 × 512 | 242,2 → 229,9 MB | 220,6 → 209,2 MB | 241,3 → 229,1 MB | 202,9 → 211,1 MB |

El pico bajó en las seis comparaciones por parejas. La mediana del pico bajó
57,8 MB (17,0 %) con las portadas grandes y 12,2 MB (5,1 %) con las medianas.
En los últimos cinco segundos el resultado fue mixto. La diferencia fue de
−4,2 MB con 1024 y +8,2 MB con 512. En este último caso el intervalo entre
rondas pasó de 199,1–207,8 MB a 199,1–213,9 MB. Estos datos no demuestran un
ahorro sostenido. Las ocho texturas ocuparon respectivamente 32 y 8 MiB en
ambas versiones.

| Tamaño | Tiempo de CPU en los primeros 4,8 s | CPU media durante la reproducción de 15 a 40 s |
| --- | ---: | ---: |
| 1024 | 921,5 → 927,6 ms | 4,38 → 4,34 % |
| 512 | 871,8 → 883,1 ms | 4,25 → 4,35 % |

El tiempo de CPU al inicio subió un 0,7 % y un 1,3 % respectivamente. Las
diferencias durante la reproducción son pequeñas. No se midió la autonomía.

### Tiempo hasta tener las ocho texturas

En los recorridos completos, la mediana pasó de 364 a 370 ms con 1024 y de
341 a 496 ms con 512. En la nueva versión aparecieron dos arranques de 496 y
573 ms con 512 y uno de 654 ms con 1024. Se repitió la parte inicial en
caliente para investigar si la espera era sistemática.

El control alternó el orden de las versiones en 12 arranques por versión,
tamaño y frecuencia de muestreo. En estos 96 arranques se paró el proceso en
cuanto aparecieron las ocho texturas en el registro. Se consultó el registro
cada 2 ms, sin la herramienta externa que mide la memoria del proceso. Por ello
las duraciones absolutas se comparan solo dentro de cada serie.

| Tamaño | Muestreo interno de 10 ms | Muestreo de 100 ms con guion de navegación |
| --- | ---: | ---: |
| 1024 | 268,6 → 272,6 ms | 268,7 → 275,8 ms |
| 512 | 280,5 → 272,5 ms | 278,6 → 274,9 ms |

No se reprodujo el retraso en estos controles. Queda abierta la posibilidad de
demoras puntuales con otras cargas de trabajo. El paquete de pruebas incluye
`first_display.py`, los tiempos por arranque y el desglose de cada recorrido.

## Calidad y verificación

- En 60 capturas se compararon 144 zonas de portada entre versiones. Coincidieron
  los 4.108.764 píxeles RGB examinados. Se incluyen miniaturas, portada lateral,
  reproductor inferior, portada ampliada, letra y cola. Se excluyeron los
  elementos en movimiento. El paquete contiene las coordenadas y diez capturas
  de ejemplo de la primera ronda con 1024.
- Pasaron `cargo clippy --locked --all-targets -- -D warnings` y
  `cargo test --locked` con 1.854 pruebas correctas, 53 omitidas y cero errores.
  Las tres nuevas pruebas cubren igualdad de píxeles, rutas alternativas y
  caducidad de resultados.
- Se ejecutaron las pruebas de interfaz `cinema`, `layout`, `mini` y `strip` con
  movimiento reducido y portadas locales. Las cuatro pasaron. El modo inmersivo
  de esas pruebas está simulado. Los recorridos de memoria usaron el ejecutable
  de distribución extraído del ZIP con la firma local verificada.
- Las pruebas usaron un perfil aislado y contenido local. Quedan fuera el
  streaming con una cuenta real, la pantalla completa de macOS en otro espacio
  y el comportamiento tras horas de escucha.

## Decisión

Mantener la reutilización de memoria para JPEG en la versión de prueba de macOS.
La reducción del pico es más clara con portadas grandes y se conserva la imagen.
Antes de extender el cambio conviene comprobar en sesiones largas si se repiten
el aumento final con 512 y las esperas puntuales. Se mantienen la resolución
original y la caché para evitar que se pierda detalle o haya que volver a cargar
portadas al navegar.
