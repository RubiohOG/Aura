# 3.1 · Estabilidad durante la reproducción en macOS

## Preguntas de la prueba

1. ¿La reproducción avanza al cambiar de canción, tamaño de ventana o página?
2. ¿La memoria de un mismo modo crece con cada visita? ¿Baja al pasar a segundo plano?
3. ¿Cuánto tiempo de CPU y cuánta energía registra macOS para el proceso en cada modo?

## Cómo repetirla

Se necesitan macOS, las herramientas de compilación de Apple, Rust, Python 3 y
FFmpeg. Cada ejecución crea un directorio nuevo. Se pueden usar rutas fuera del
repositorio. El directorio de análisis también debe ser nuevo.

```sh
cargo build --locked --release
python3 -B tools/phase3/soak.py target/release/ytm-rs target/ensayo --pilot
python3 -B tools/phase3/soak.py target/release/ytm-rs target/sesion --style strip --cycles 10
python3 -B tools/phase3/analyze.py target/sesion target/resultados
```

El ensayo de 72 segundos comprueba las acciones en un horario acelerado. La prueba
principal mantiene **un solo proceso** en ejecución durante diez ciclos de tres
minutos y añade doce segundos para comprobar la última transición. El formato del
mini se elige al iniciar el proceso. Se puede repetir con `--style pill` para la
píldora. La ventana principal mide 1240 × 780 pt. AppKit deja visibles 40 pt de
la ventana de prueba sin enfocarla. La pantalla completa usa la composición
inmersiva en esa superficie. No se crea un espacio de macOS.

El perfil es nuevo, sin sesión iniciada, con volumen cero, cristal adaptativo,
reproductor inmersivo y reducción de animaciones. Se usan copias locales de AAC
de unos 30 s, una letra sintética sincronizada por líneas y un JPEG distinto por
pista. Las imágenes se sirven desde la interfaz de bucle local. Alternan 512 y
1024 píxeles. La aplicación puede hacer consultas públicas habituales sin sesión.
No se incluyen perfiles, bases de datos ni registros completos en los resultados.

### Secuencia de cada ciclo

| Desde el inicio del ciclo | Acción |
| --- | --- |
| 0–26 s | Descargas, Ajustes y vuelta a Descargas |
| 26–46 s | Abrir el reproductor y mostrar la letra en la vista inmersiva |
| 46–61 s | Mostrar la cola |
| 61–78 s | Ver la portada, recuperar la letra y cerrar la vista inmersiva |
| 78–102 s | Abrir el mini con letra y volver a la ventana principal |
| 102–174 s | Minimizar la ventana y dejar que termine el plazo de limpieza de 60 s |
| 174–180 s | Restaurar la ventana y comprobar la reproducción |

El primer clic inicia la cola. Las canciones terminan solas, sin saltos
programados. Se recoge el estado de la interfaz cada cinco segundos y se valida
la secuencia de pistas, el volumen, los ajustes de reproducción y la vista
esperada. Para detectar posibles bloqueos se compara el tiempo transcurrido con
el avance de la posición, sumando 30 s cuando cambia la pista. Se marca para
revisión una diferencia superior a un segundo entre dos observaciones, una
posición que retrocede o se detiene o una pista omitida. Esta tolerancia es un
criterio diagnóstico. La prueba silenciada no permite descartar microcortes de
audio ni evaluar la calidad de la salida.

### Medidas y límites

- El modo de prueba `YTM_PROBE_RUBIOH=soak` se activa en un perfil de prueba
  silenciado, en segundo plano y sin sesión. El generador de eventos espera
  hasta la siguiente acción. La orden `probe` registra el estado sin generar
  una captura ni asignar sus píxeles. Así se evita el redibujado cada 30 ms de
  los guiones pensados para pruebas de interacción. Las sondas y el registro
  de texturas aún pueden provocar despertares.
- El muestreador externo lee los contadores del proceso cada segundo. La RAM
  es la huella física en MB decimales. El pico es el máximo observado entre
  muestras. Los contadores internos de texturas se registran en MiB. No se
  suman a la huella física.
- El 100 % de CPU equivale a un núcleo. La potencia media en mW es la diferencia
  del contador de energía del proceso, en mJ, dividida por el tiempo en segundos.
  Es una estimación atribuida al proceso. El consumo de todo el Mac, la pantalla
  y la autonomía de la batería quedan fuera de esta prueba.
- Las cifras globales incluyen los cambios de vista y el arranque en frío. Para
  comparar modos se usan los intervalos estables de `WINDOWS` en `soak.py`.
  La columna `other` reúne arranque, transiciones e intervalos de asentamiento.
  Las doce muestras de margen se conservan con la etiqueta `tail` y se excluyen
  de los agregados. Los controles de reproducción sí incluyen ese margen.
- Una huella estable durante media hora puede descartar un crecimiento evidente
  en esta secuencia. No descarta fugas lentas ni permite extrapolar al catálogo
  de una cuenta real, a streaming Premium o a sesiones de varias horas.

## Resultados en el Mac de prueba

Apple M5 Pro con macOS 27.3. Compilación de distribución local con el modo de
instrumentación descrito arriba. Los resultados corresponden al proceso de
prueba. No se sustituyó la aplicación instalada.

| Vista | Muestras de 1 s | Mediana de RAM (MB) | Pico (MB) | CPU media (%) | Potencia media (mW) |
| --- | ---: | ---: | ---: | ---: | ---: |
| Toda la sesión | 1800 | 209,2 | 259,8 | 4,05 | 22,9 |
| Descargas | 100 | 236,4 | 257,3 | 4,79 | 19,9 |
| Ajustes | 80 | 246,5 | 257,3 | 4,76 | 22,4 |
| Letra sincronizada | 140 | 239,2 | 254,0 | 6,70 | 38,0 |
| Cola | 100 | 233,7 | 253,6 | 3,41 | 14,1 |
| Solo portada | 80 | 210,8 | 216,2 | 2,26 | 12,8 |
| Mini en formato de franja | 130 | 197,5 | 242,6 | 4,41 | 23,0 |
| Minimizada durante el primer minuto | 540 | 122,7 | 149,3 | 1,53 | 9,4 |
| Minimizada tras la limpieza | 80 | 93,9 | 102,8 | 1,32 | 7,8 |
| Ventana recién restaurada | 30 | 244,9 | 254,9 | 4,32 | 18,0 |
| Arranque, cambios y asentamiento | 520 | 233,6 | 259,8 | 6,41 | 39,5 |

### Continuidad

Las 360 observaciones de los 1.800 s principales mostraron reproducción activa
y avance de la posición, sin fallos de página ni esperas de carga del audio. La
diferencia máxima entre dos controles de reloj consecutivos fue de 64 ms respecto
al avance esperado. Se observaron 59 cambios de pista, 20 de ellos entre dos
comprobaciones con la ventana minimizada. Se recuperó la ventana en las diez
ocasiones. No hubo cierres imprevistos ni avisos de audio durante esos 30 minutos.

La ventana estuvo minimizada durante el 40 % de la sesión. La mediana de la
huella física en los intervalos estables con ventana visible fue de 233,5 MB.
La energía acumulada que el sistema atribuye al proceso fue de 41,29 J.

### Evolución de la memoria

Para reducir el peso del arranque en frío se comparan las medianas de los ciclos
1 a 3 con las de los ciclos 8 a 10. Cada dato es la mediana de tres valores por
ciclo calculados en la misma vista.

| Intervalo | Primeros tres ciclos | Últimos tres ciclos | Diferencia |
| --- | ---: | ---: | ---: |
| Ciclo completo | 205,9 MB | 214,8 MB | +8,9 MB |
| Mini con letra | 187,1 MB | 199,8 MB | +12,7 MB |
| Minimizada tras la limpieza | 90,1 MB | 100,8 MB | +10,7 MB |
| Ventana recién restaurada | 242,5 MB | 253,1 MB | +10,7 MB |

Las portadas alcanzaron 26 MiB en el primer ciclo, 41 MiB en el segundo y
50 MiB en los ocho siguientes. Los controles que se registraron al volver de
la minimización mostraron 0 MiB de portadas antes de la recarga en los diez
ciclos. El resto de texturas en ese punto sumaba 2,3 MiB. Se observaron como
máximo dos búferes de audio. Los contadores de texturas se registran al dibujar,
por lo que no se conoce el instante exacto en que se liberó cada textura
mientras la ventana estaba minimizada.

La RAM pendiente de explicar creció incluso al comparar los ciclos 3 a 5 y 8 a 10,
con el mismo pico de texturas de portadas. La mediana por ciclo pasó de 208,8 a
214,8 MB. Una tendencia en una única sesión no basta para atribuir esos 6 MB a
una fuga ni para proyectar un crecimiento por hora.

### Incidencia en el margen de diagnóstico

En los 12 s posteriores a la medición se inspeccionó el mismo proceso de prueba
con `vmmap -summary` y `leaks --quiet --noContent --nostacks`, aproximadamente
en los segundos 1.801 y 1.806. Esas herramientas pueden detener brevemente el
proceso. Se registró un aviso del dispositivo de audio en el segundo 1.802 y
un desfase de 1,48 s entre los controles de 1.805 y 1.810 s. Hubo un cambio
de pista adicional. La coincidencia temporal con la inspección impide atribuir
el incidente a la reproducción normal. El analizador marca esta muestra para
revisión y devuelve un código de error. Se conservan el aviso y el desfase en
`result.json`, así como los datos de este tramo en los CSV.

La inspección final con `leaks` señaló 1.849 bloques con un total de 516.432 bytes.
Entre los objetos marcados se encontraron instancias de `MPMediaItemArtwork`,
que representan las portadas en los controles multimedia de macOS. El tamaño
señalado es mucho menor que la diferencia de huella física. Son métricas con
distintos alcances y no se puede atribuir todo el aumento a esos bloques.

## Controles adicionales

Se repitió un ciclo de 180 s con el reproductor en formato de píldora y 12 s
de margen, sin inspección de la memoria con herramientas de diagnóstico. Pasaron
las 38 comprobaciones. Se registraron cinco cambios de pista en el intervalo y
uno en el margen, sin avisos de audio. Los 13 s estables del mini en este ciclo
registraron 186,9 MB de mediana, 6,71 % de CPU media y 37,0 mW. Una ronda no
permite concluir qué formato es más eficiente.

Se comprobó también la píldora con el procedimiento de la fase 1, usando
primero el paquete firmado de la optimización JPEG y luego la compilación de
prueba sin activar el nuevo modo de instrumentación. Se dejaron 15 s de arranque
y se midieron 30 s por versión, con los mismos archivos y visibilidad.

| Ejecutable | RAM mediana | CPU media | Potencia media | Fotogramas por segundo |
| --- | ---: | ---: | ---: | ---: |
| Paquete firmado | 188,5 MB | 5,67 % | 26,1 mW | 25,6 |
| Compilación de prueba | 186,5 MB | 5,49 % | 33,8 mW | 25,9 |

Las cifras de RAM y CPU son próximas. La potencia difiere entre estas dos
muestras cortas, por lo que tampoco se puede afirmar que la instrumentación
sea neutra para la estimación de energía.

```sh
python3 -B tools/phase3/soak.py target/release/ytm-rs target/pildora --style pill --cycles 1
python3 -B tools/phase3/analyze.py target/pildora target/resultados-pildora
python3 -B tools/phase1/measure.py "$PAQUETE" target/control-firmado mini --rounds 1 --seconds 30 --recommended
python3 -B tools/phase1/measure.py target/release/ytm-rs target/control-prueba mini --rounds 1 --seconds 30 --recommended
```

### Controles multimedia de macOS

Se usan los ejecutables extraídos de los paquetes firmados antes y después
del cambio de JPEG. Cada caso usa otro perfil. Solo se desactivan los controles
multimedia del sistema en el caso `off`. Las portadas siguen visibles en la
aplicación. Se verifica la canción activa al principio y a los 49 s antes de
inspeccionar el proceso. Estos casos sirven para comparar objetos señalados por
`leaks`. El guion convencional solicita redibujados frecuentes, por lo que no se
usan para comparar potencia ni CPU.

```sh
python3 -B tools/phase3/media.py "$PAQUETE" target/controles --previous "$ANTERIOR"
```

| Caso | Cambios | Controles de macOS | Raíces MPMediaItemArtwork | Total de bloques señalados | Bytes señalados |
| --- | ---: | --- | ---: | ---: | ---: |
| JPEG actual, canción fija | 0 | Activados | 0 | 10 | 352 |
| JPEG actual, cola | 15 | Activados | 12 | 75 | 3.696 |
| JPEG actual, cola | 15 | Desactivados | 0 | 9 | 288 |
| Paquete anterior, cola | 15 | Activados | 15 | 208 | 57.008 |

Los dos totales de la derecha incluyen todas las clases de objetos que marcó la
herramienta. Cada condición se midió una vez. Los recuentos de raíces corresponden
a `ROOT LEAK` de la clase indicada y no son el número exacto de imágenes que están
ocupando memoria. En los cuatro casos apareció un aviso del dispositivo de audio
tras el último control de reproducción, durante la inspección con `leaks`. No
apareció ese aviso antes de la inspección en ninguno de los cuatro casos.

Se reproduce la retención de portadas con la compilación anterior a la
optimización JPEG y con la actual. Desactivar los controles del sistema en el
perfil aislado elimina la señal de esa clase. Es un resultado coherente con la
ruta que envía metadatos a macOS y permite seguir usando las portadas grandes.

## Recomendación

Mantener el cambio de JPEG y los controles multimedia. Antes de pasar a la
auditoría visual, revisar el ciclo de vida de las imágenes de Ahora suena en
macOS en una corrección independiente. En `src/media.rs`, `show` entrega los
metadatos. En `vendor/souvlaki/src/platform/macos/mod.rs` se crean un `NSImage`
y un `MPMediaItemArtwork` con `alloc` e inicialización. No se aprecia una
liberación equilibrada al publicar la portada o al descartarla si cambia la
canción. El bloque que solicita la imagen puede sobrevivir a la carga. Una
corrección debe conservar la imagen mientras pueda pedirla macOS.

Conviene volver a medir con el mismo guion tras esa corrección y comprobar
que el Centro de control muestre la imagen correcta al cambiar rápidamente de
pista y que sigan funcionando las teclas multimedia. Si la huella continúa
subiendo con las texturas ya liberadas, habrá que contrastar una cola con
imágenes repetidas y otra con imágenes nuevas. No se han cambiado la gestión
de objetos nativos, el audio, las animaciones ni la calidad de las imágenes
durante esta subfase.

## Verificación y archivos

- `cargo clippy --locked --all-targets -- -D warnings` y la compilación con
  `cargo build --locked --release` terminaron correctamente. Permanecen los
  avisos anteriores de las dependencias `souvlaki` y `block`.
- En la primera ejecución de `cargo test --locked` falló la prueba de idiomas
  porque intentó leer `locales/.DS_Store` como directorio. Se apartó temporalmente
  el archivo de Finder y se restauró al terminar. Pasaron 1.854 pruebas, con
  53 omitidas y cero errores. La prueba sigue siendo sensible a ese archivo.
- Los CSV de muestras, ciclos y modos permiten recalcular los resultados.
  `states.csv` conserva los estados y `cache.csv` los contadores de texturas
  con tiempos aproximados en segundos. `result.json` distingue las observaciones
  principales de las que incluyen el margen. `media.csv` contiene la comparación
  de los controles del sistema con las huellas SHA-256 de los dos ejecutables.
- La carpeta `pildora` contiene la sesión de tres minutos y `controles` incluye
  las muestras y las huellas de las dos pruebas breves. El parche es incremental
  sobre el estado de trabajo anterior a la subfase 3.1.
