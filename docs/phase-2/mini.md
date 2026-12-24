# Minirreproductor en macOS

## Qué causaba la diferencia de memoria

La franja mide 400 × 112 pt y la píldora mide 292 × 58 pt en el perfil de prueba. En las
mediciones originales, AppKit dejaba 40 pt de la franja en pantalla. El borde derecho
de la píldora quedaba a 908 pt fuera de la pantalla. Su reloj seguía activo aunque
macOS dejara de presentar los fotogramas.

Con `vmmap -summary`, la memoria marcada como modificada en `owned unmapped (graphics)`
pasaba de 90,7 MiB a unos 2,7 MiB al quedar fuera de pantalla. Se reprodujo el cambio
en ambos sentidos en una compilación de diagnóstico. Con 40 pt visibles, los dos formatos
registraron 90,7 MiB en esa categoría, incluso con una franja sin controles. Desactivar
el cristal mantuvo la diferencia de visibilidad. Los 87,4 MB de la comparación histórica
medían estados distintos.

En las pruebas de macOS con `YTM_BACKGROUND`, se ajusta la posición después de cambiar
el tamaño. El banco de pruebas comprueba la geometría, la visibilidad que comunica AppKit,
la reproducción, la letra y la portada. Las ventanas de uso normal conservan sus posiciones.

## Cambios de reproducción

- Con **Immersive player** y **Reduce playback animations**, la espera entre repintados
  del progreso depende de la duración, la velocidad, la escala y la longitud de la barra
  o del anillo. El intervalo va de unos 33 a 500 ms. Para una duración desconocida es de 100 ms.
- La letra solicita su propio repintado al llegar el siguiente verso, con el desfase del
  dispositivo y la canción. En la píldora, las transiciones de líneas pueden pedir hasta
  unos 30 fotogramas por segundo. El barrido por palabras conserva su ritmo original.
  Los gestos, los menús, las animaciones y los cambios de portada pueden adelantar un fotograma.
- Al quedar tapado por completo, el mini de audio usa la espera de la ventana oculta.
  El motor continúa reproduciendo. El vídeo en imagen dentro de imagen mantiene su tratamiento.
- Diez segundos después de abrir el mini se reducen las texturas del desenfoque y se
  revisa una vez la caché de portadas. Si supera los 8 MiB se retiran las más antiguas
  hasta acercarse a 6 MiB. Se conservan las texturas de los últimos fotogramas aunque
  superen ese objetivo. El presupuesto habitual de la ventana principal sigue en 64 MiB.
  Al volver se recargan las portadas necesarias, desde disco cuando están disponibles.
  Una imagen que no cupiera en disco podría necesitar otra descarga.

## Cómo repetir la comprobación

Con un ejecutable local para Apple Silicon, en la raíz del proyecto y con un directorio
temporal nuevo por ejecución, se puede usar el siguiente bloque.

```sh
bin=target/release/ytm-rs
out=$(mktemp -d)
python3 -B tools/phase1/check.py "$bin" "$out/vistas" mini strip mini-next layout --reduced --covers
python3 -B tools/phase1/verify.py "$out/vistas/mini" "$out/vistas/strip" "$out/vistas/mini-next" "$out/vistas/layout"
python3 -B tools/phase1/measure.py "$bin" "$out/visibles" mini strip-quiet --recommended --rounds 3 --seconds 12
python3 -B tools/phase1/measure.py "$bin" "$out/tapados" mini-covered strip-covered --recommended --rounds 1 --seconds 12
```

El control de visibilidad requiere que el borde izquierdo de la pantalla principal esté
libre. El proceso de cobertura comprueba el identificador de proceso, las dimensiones y
la intersección con cada pantalla antes de cubrir la ventana de prueba. Si alguna
condición de visibilidad no se cumple, la medición se interrumpe.

## Prueba con portadas grandes

En una prueba adicional de desarrollo se sirvieron por HTTP local ocho carátulas
sintéticas de 1024 × 1024 px. Se usó el generador de `tools/phase1/covers.swift` con
tamaño 1024, amplitud del ruido 3 y compresión JPEG 0,80. Cada imagen comprimida
cabía en la caché de disco. Se registraron las texturas con `YTM_MEM=1` y la huella
física con `tools/phase0/sample.c`.

| Formato | Texturas de portadas antes → después → al volver | Huella física antes → después |
| --- | ---: | ---: |
| Franja | 32 → 4 → 32 MiB | 316,7 → 286,6 MB |
| Píldora | 32 → 4 → 32 MiB | 312,2 → 282,2 MB |

Se comparan los segundos 12 a 14 con el segundo 16 del mismo proceso, antes de tapar la
ventana. La entrada al mini se solicitó en el segundo 5. Con el código anterior se
mantuvieron 32 MiB de portadas durante la misma prueba. Este ahorro varía con la caché
de cada sesión. La prueba estándar utiliza unas carátulas más pequeñas y no alcanza
el umbral de 8 MiB.

## Resultados de la versión para Apple Silicon

En un M5 Pro con 24 GiB, macOS 27.3 y alimentación de red, se compararon dos compilaciones locales firmadas con el mismo protocolo de visibilidad. Se utilizaron perfiles nuevos y una pista AAC local de ocho minutos silenciada, con letra por líneas. Se activaron el cristal adaptativo, el reproductor inmersivo y la reducción de animaciones. Se alternó el orden de las versiones y se midió un proceso a la vez.

Las flechas van de la referencia de la fase 2 con la posición de prueba corregida a la versión optimizada. Cada proceso se estabilizó durante 15 segundos antes de medir otros 12. Para cada formato visible se muestra la mediana de tres ejecuciones independientes. Los casos tapados tienen una ejecución por versión y son orientativos.

| Estado | Huella (MB) | CPU (% de un núcleo) | Potencia estimada (mW) | Despertares por segundo |
| --- | ---: | ---: | ---: | ---: |
| Píldora visible | 210,5 → 195,4 | 9,44 → 6,04 | 43,3 → 23,7 | 73,9 → 40,0 |
| Franja visible | 192,6 → 193,6 | 2,98 → 1,63 | 11,8 → 8,5 | 21,1 → 13,2 |
| Píldora tapada | 110,8 → 97,1 | 2,47 → 1,36 | 9,0 → 6,9 | 38,3 → 10,2 |
| Franja tapada | 94,7 → 99,1 | 1,66 → 1,24 | 7,8 → 7,0 | 19,5 → 10,1 |

La huella es la mediana de las lecturas de memoria física del proceso, en MB decimales. La CPU es su media temporal. La potencia se estima con la diferencia del contador de energía del proceso dividida por el tiempo de muestreo. Estas pruebas no miden horas de autonomía ni el gasto total del Mac. Las diferencias pequeñas entre ejecuciones requieren cautela.

La píldora redujo la CPU un 36,1 % y la franja un 45,5 %. En las tres rondas, el uso de
CPU y la potencia estimada fueron inferiores a la referencia en los dos formatos visibles.
La memoria de la píldora bajó unos 15 MB. Con portadas pequeñas, la franja registró
1 MB más al estar visible y 4,4 MB más tapada. La prueba con la franja tapada pasó de
19,5 a 10,1 despertares por segundo. Conviene repetir ese caso en una sesión más larga
antes de sacar conclusiones sobre la memoria en segundo plano.

## Validación

- Clippy con avisos tratados como errores y pruebas de Rust con el archivo de bloqueo.
  Pasaron 1.849 pruebas y se omitieron 53. Se conservaron los avisos previos de las dependencias.
- Cuarenta capturas de la aplicación de desarrollo en las pruebas de píldora, franja,
  cambio de canción y distribución de la ventana. Se comprobaron reproducción, letra,
  portada, controles y vuelta a la cola. Las seis capturas de la franja en reposo de las
  mediciones de versión coincidieron byte por byte.
- Se probaron tres ciclos de apertura y cierre de cada formato, el desplazamiento a otra
  posición de la canción, la cola abierta durante la limpieza, el regreso tras tapar el mini,
  la opción de reducción de animaciones desactivada y una letra con tiempos por palabra.
- Se verificó la firma local del paquete para Apple Silicon después de extraerlo y se
  comparó el ejecutable con el original del paquete. Se usó esa copia en las mediciones.
  Las pruebas no utilizaron la cuenta personal, la salida de audio audible ni el Llavero.

En los CSV, `REF` identifica la referencia y `NEW` la compilación optimizada. `mini` es
la píldora y `strip-quiet` la franja. El sufijo `-covered` indica una ventana cubierta.
La columna de fotogramas queda vacía cuando no hay intervalos completos de registro
tras el calentamiento.
