# Reproducción a pantalla completa en macOS

## Cuándo se ahorran fotogramas

La ventana se actualizaba unas 29 veces por segundo incluso después de ocultarse
la barra de progreso. Con **Immersive player** y **Reduce playback animations**,
ahora la vista deja de preparar los botones ocultos al terminar el fundido. Mientras
la canción avanza, elige la siguiente actualización según lo que sigue visible.

- **Portada**. Una imagen estática puede esperar hasta 500 ms. Mover el puntero o
  pulsar una tecla despierta la ventana sin esperar a que venza ese plazo.
- **Cola**. Con las barras del tema en reproducción a la vista, el intervalo baja
  a 100 ms. Si se desplaza la lista y las barras salen de la zona visible, vuelve
  a aplicarse el intervalo de la portada.
- **Letra por líneas**. Los cambios de verso conservan la cadencia de la versión
  anterior. Entre cambios, se usa el reloj de la letra con la latencia de salida,
  el ajuste de la canción y la velocidad de reproducción. Se adelanta la siguiente
  actualización para el desplazamiento, la entrada o la salida de una línea. Las
  filas visibles siguen animándose hasta terminar el movimiento y el brillo.
- **Letra por palabras**. Se mantiene la cadencia del resaltado. También se respeta
  la opción de actualizar la letra a la frecuencia de la pantalla.

El vídeo, las animaciones de portada, el visualizador y los fondos animados
conservan sus actualizaciones. El cambio afecta al dibujo de la interfaz. El motor
de audio, la selección de calidad y el acceso a la cuenta se mantienen intactos.

## Cómo repetir la medición

Se comparan el ejecutable para Apple Silicon de la versión del minirreproductor
(`REF`) y el de esta entrega (`NEW`). Para cada versión se necesita una carpeta
de resultados nueva.

```sh
python3 -B tools/phase1/measure.py "$REF" "$ANTES" \
  full-quiet-lyrics full-art full-queue --recommended --rounds 3 --seconds 15
python3 -B tools/phase1/measure.py "$NEW" "$DESPUES" \
  full-quiet-lyrics full-art full-queue --recommended --rounds 3 --seconds 15
```

En cada ronda se rota el orden de las tres vistas. Cada ejecución reproduce una
pista local silenciada con una cola de 20 canciones. La letra incluye traducción y
cambia cada tres segundos. Se activan el cristal adaptativo, el reproductor inmersivo
y la reducción de animaciones. Se dejan 15 segundos para el arranque y se mide el
proceso durante los 15 segundos siguientes, sin entradas programadas en ese tramo.

Se comprueban la reproducción, la portada, la vista activa y la geometría. El banco
usa `YTM_FAKE_FULLSCREEN` en una ventana de 1240 × 780 pt, con 40 pt visibles y sin
oclusión según AppKit. Permite comparar el diseño a pantalla completa sin cambiar
el espacio de trabajo del Mac. Quedan fuera de esta prueba las transiciones nativas
de macOS, la reproducción en red con cuenta personal y el consumo de la pantalla.

## Resultados en Apple Silicon

Cada celda indica la mediana de tres ejecuciones en un Mac con M5 Pro y 24 GB
de memoria, de la versión anterior a la nueva. La CPU se expresa como porcentaje
de un núcleo. La huella física es la mediana de memoria del proceso en MB decimales.

| Vista | CPU (%) | Cambio relativo de CPU | Huella (MB) | Potencia estimada de CPU (mW) | Despertares por segundo |
| --- | ---: | ---: | ---: | ---: | ---: |
| Letra por líneas | 7,93 → 6,12 | −22,8 % | 226,74 → 229,29 | 36,69 → 29,90 | 42,3 → 32,6 |
| Portada | 6,22 → 1,73 | −72,2 % | 227,40 → 226,25 | 23,83 → 7,92 | 44,2 → 12,4 |
| Cola | 7,28 → 3,42 | −53,0 % | 225,85 → 227,79 | 27,22 → 14,03 | 42,8 → 20,6 |

En las nueve comparaciones por vista y ronda bajaron la CPU y la potencia estimada.
La potencia se obtiene dividiendo el incremento del contador de energía del proceso
entre el tiempo de muestreo. Bajó un 18,5 % con letra, un 66,8 % con portada y un
48,5 % con cola. Estos datos no permiten calcular horas de batería.

La RAM varió entre −1,15 MB y +2,55 MB según la vista. Las tres rondas cortas
no muestran un ahorro sistemático de memoria. El mayor beneficio aparece cuando la
imagen permanece fija. Las canciones con versos más breves, los efectos continuos
y el resaltado por palabras pueden necesitar más actualizaciones.

La mediana de fotogramas por segundo registrada en las ventanas de muestreo pasó
de 28,90 a 18,25 con letra, de 28,85 a 2,00 con portada y de 28,80 a 9,80 con cola.
En la letra este valor incluye las pausas entre transiciones. Los fundidos y
desplazamientos activos por línea siguen solicitando un fotograma cada 33 ms.
Las seis capturas de la portada durante la comparación coincidieron byte por byte.

## Validación

- Se ejecutaron `cargo clippy --locked --all-targets -- -D warnings` y
  `cargo test --locked`. Pasaron 1.851 pruebas, ninguna falló y se omitieron
  53. Se mantienen los avisos previos de las dependencias `souvlaki` y `block`.
  Las dos pruebas nuevas cubren desplazamiento anticipado, cambios de velocidad,
  versos solapados y el final del brillo de la última palabra.
- La compilación de desarrollo pasó las comprobaciones de ventana principal,
  reproductor clásico, vista inmersiva, píldora y franja. Se capturaron 43 imágenes
  en esos cinco recorridos. También se probó una canción sin letra.
- La versión de distribución se firmó localmente. Tras extraer el ZIP se verificó
  la firma y se comparó el ejecutable byte por byte con el empaquetado.
  Las pruebas se hicieron con perfiles separados, sin acceso a la cuenta personal
  ni al Llavero y sin sustituir la aplicación instalada.
- En la copia extraída se comprobó que los controles se ocultaban y volvían al
  mover el puntero. Se probó la pausa con el teclado, la reanudación, el salto
  hacia delante, el desplazamiento manual, la recuperación del seguimiento
  y el cambio entre cola y letra.
- Se compararon los píxeles de la cola entre versiones, ronda a ronda. Las únicas
  diferencias aparecieron en las barras animadas del tema activo, entre 16 y 20
  píxeles por imagen.
- Como controles adicionales se tomaron intervalos de cinco segundos, una vez
  terminadas las entradas simuladas. El resaltado por palabras registró 57,4 fps,
  la letra por líneas con alta frecuencia 85,6 fps y el texto sin tiempos 2,0 fps.
  Con la reducción desactivada, la portada registró 28,9 fps. Con el fondo animado
  activado registró 28,8 fps. Son comprobaciones puntuales, separadas de las tres
  rondas de rendimiento.

El paquete de pruebas incluye `Mediciones.csv` con las 18 ejecuciones,
`Muestras.csv` con 270 lecturas de un segundo, `Ventanas.csv` con el estado de
cada ventana y `Ejecutables.txt` con las huellas SHA-256 de los dos binarios.
Las capturas de la aplicación usan una portada de prueba creada para el proyecto.
