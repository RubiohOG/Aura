# 3.1.1 · Vida útil de las portadas en los controles multimedia de macOS

## Qué cambia

En la [prueba de estabilidad](estabilidad.md) aparecieron objetos
`MPMediaItemArtwork` sin liberar al cambiar de canción. La integración con
Ahora suena de macOS está en `vendor/souvlaki/src/platform/macos/mod.rs`.

- El reproductor publica el título, el artista y el álbum antes de iniciar la
  carga de la imagen. Se equilibra la propiedad de las cadenas de texto nativas.
- La descarga sigue en segundo plano, con un grupo de liberación automática para
  sus objetos temporales. Si falta la imagen o sus dimensiones son inválidas se
  conservan los metadatos de la canción sin intentar publicar la portada.
- El bloque que responde a las solicitudes de macOS mantiene una referencia
  fuerte a la imagen original. Se entrega al sistema una referencia al bloque
  y se libera la copia local. El objeto de portada se mantiene vivo mientras lo
  necesita el sistema. Esto evita que se pierda la imagen si macOS la pide de
  nuevo al abrir los controles.
- La publicación de la portada se programa en la cola principal. Inmediatamente
  antes de publicarla se comprueba que la canción siga siendo la misma. Desactivar
  los controles invalida las solicitudes pendientes.
- También se corrigió la retención del gestor de eventos al alternar los controles
  multimedia. La entrega de los seis bloques de comandos sigue el mismo criterio
  de propiedad. Antes de la corrección quedaban uno, dos, tres y cuatro gestores
  vivos después de sucesivas desactivaciones. En la nueva versión quedó uno activo
  durante cada conexión y cero tras cada desconexión.

Se conserva la resolución, el procesamiento JPEG, la caché de la interfaz, el
cristal adaptativo y el motor de audio. Los controles de macOS siguen habilitados
en las pruebas principales. El registro de comandos y la publicación inicial de
metadatos pertenecen al código compartido de la dependencia para plataformas
Apple. La prueba se ha realizado exclusivamente en macOS.

## Prueba nativa

Se usa un proceso local que enlaza la misma biblioteca y consulta su propio
`MPNowPlayingInfoCenter`. El servidor de prueba demora una portada de 512 px
hasta que se publica otra de 1024 px. Se comprueban la representación TIFF de la
imagen nativa, el título y la posición antes y después de que llegue la primera.
Al cambiar a una pista sin carátula se espera que las referencias débiles de la
imagen y de la portada queden vacías. El ejecutable de prueba con la biblioteca
anterior agotó el plazo de ocho segundos en esta comprobación.

También se prueba una imagen dañada seguida de una válida y una descarga pendiente
al desactivar los controles. Se comprueba que reproducción, pausa, alternancia,
siguiente, anterior y cambio de posición queden habilitados o deshabilitados
según corresponda. Se valida la vida útil del gestor durante cuatro ciclos.
Esta prueba no envía teclas físicas ni abre el Centro de control del usuario.

## Cómo repetir las comprobaciones

Desde la raíz del proyecto, en macOS con las herramientas de Apple, Rust,
Python 3 y FFmpeg. Usar directorios nuevos para los resultados. `ANTES` identifica
el ejecutable de la subfase 3.1 y `DESPUES` el de esta entrega.

```sh
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked --release
python3 -B tools/phase3/artwork.py target/nativo --deps target/release/deps
python3 -B tools/phase3/media.py "$DESPUES" target/controles-311 --previous "$ANTES"
python3 -B tools/phase3/soak.py "$DESPUES" target/sesion-311 --cycles 10 --style strip --leaks
python3 -B tools/phase3/analyze.py target/sesion-311 target/resultados-311
```

La medición larga sigue la misma secuencia y los mismos intervalos de la
subfase 3.1. La opción `--leaks` espera a que terminen los 1.800 s de medición
y los 12 s de margen antes de pedir a macOS que inspeccione el proceso. Así se
evita que una pausa provocada por la inspección afecte a los controles de
reproducción. El resultado de la inspección y los avisos posteriores se guardan
por separado en `leaks.json`. La prueba original de la subfase 3.1 utilizó el
margen para inspeccionar el proceso. La comparación de rendimiento se limita a
los primeros 1.800 s de cada versión.

## Controles con pistas cortas

Cada prueba local usa un perfil limpio, el volumen de la app a cero y la misma
ventana en Descargas. Las pistas cortas duran unos tres segundos. En la prueba
de canción fija se conserva el audio de larga duración. Tras la comprobación
de los 49 s se ejecuta `leaks`. Los recuentos se refieren a los objetos marcados
como raíz de una fuga por esa herramienta.

| Versión | Cambios de pista | Controles de macOS | Raíces MPMediaItemArtwork | Raíces NSImage | Bloques totales | Bytes totales |
| --- | ---: | --- | ---: | ---: | ---: | ---: |
| 3.1 | 15 | Activados | 9 | 0 | 75 | 3.696 |
| 3.1.1 | 15 | Activados | 0 | 0 | 9 | 288 |
| 3.1.1 | 15 | Desactivados | 0 | 0 | 9 | 288 |
| 3.1.1 | 0 | Activados | 0 | 0 | 9 | 288 |

Los recuentos de la versión anterior pueden variar entre ejecuciones. La
comparación usa las nueve raíces detectadas al repetir el caso en la misma
serie. La prueba original de la subfase 3.1 con la compilación empaquetada
anterior había dado doce. Los nueve bloques de la versión nueva incluyen todas
las clases señaladas. Ninguno figura como raíz de portada o de imagen nativa.
Los 288 bytes también están presentes en el control sin integración multimedia.
No se puede identificar su procedencia solo con estos datos.

Las capturas de la primera y la última pista de ambas versiones se compararon
en 18 regiones. Los 154.100 píxeles RGB de las miniaturas, la portada lateral y
la barra de reproducción coincidieron. Se excluyeron los elementos animados.

Los cuatro recorridos terminaron la parte de reproducción sin avisos. En los
cuatro se registró un aviso del dispositivo de audio después del último control
mientras se ejecutaba el inspector. El análisis de fugas se limita a la copia
de prueba en silencio.

## Sesión de 30 minutos

Se ejecutó la app en modo de distribución, extraída del ZIP y firmada
localmente. Se repitieron los diez ciclos de tres minutos de la
[secuencia original](estabilidad.md) con AAC locales, portadas de 512 y
1024 px, cristal adaptativo, reproductor inmersivo y animaciones reducidas.
La vista inmersiva se mostró en una ventana de prueba. Se alternaron letra,
cola, portada, mini en formato de franja, minimización y restauración.

| Medida del proceso | 3.1 | 3.1.1 |
| --- | ---: | ---: |
| Mediana de memoria física | 209,16 MB | 203,84 MB |
| Máximo de memoria física | 259,80 MB | 249,22 MB |
| Mediana con la ventana visible y estable | 233,51 MB | 227,13 MB |
| CPU media, con un núcleo al 100 % | 4,05 % | 4,03 % |
| Potencia media estimada | 22,94 mW | 21,05 mW |
| Energía estimada en 30 minutos | 41,29 J | 37,89 J |

Para comparar el principio y el final se toma la mediana de memoria física
de cada ciclo y se calcula la mediana de los ciclos 1 a 3 y la de los ciclos
8 a 10. Se usa el mismo procedimiento para las muestras de la ventana
minimizada después de que se liberen las texturas.

| Memoria en MB | Ciclos 1 a 3 | Ciclos 8 a 10 | Variación |
| --- | ---: | ---: | ---: |
| 3.1, ciclo completo | 205,91 | 214,81 | +8,90 |
| 3.1.1, ciclo completo | 202,97 | 204,52 | +1,55 |
| 3.1, minimizada tras la limpieza | 90,11 | 100,83 | +10,72 |
| 3.1.1, minimizada tras la limpieza | 84,51 | 84,13 | −0,38 |

En la versión nueva, las 360 comprobaciones de reproducción registraron
59 cambios naturales de canción en media hora, 20 de ellos con la ventana
minimizada. La mayor discrepancia entre el reloj y el avance de reproducción
en un intervalo de unos cinco segundos fue de 64 ms. Las texturas de portadas
alcanzaron un máximo de 50 MiB y bajaron a cero en los diez ciclos. Se
registraron como máximo dos búferes de audio.

La sesión y los 12 s de margen acabaron sin avisos de audio ni errores.
Después, durante la inspección de memoria, apareció un aviso del dispositivo
de audio. El inspector puede detener brevemente el proceso. En la versión
anterior se inspeccionó en torno al segundo 1.806 y en esta tras el 1.812.

La inspección de la nueva versión encontró cero raíces de tipo
`MPMediaItemArtwork` o `NSImage`. Señaló 159 bloques por un total de
5.088 bytes, frente a los 1.849 bloques y 516.432 bytes que señaló al final
de la prueba anterior. Estos totales incluyen todos los tipos de memoria
detectados por el inspector. No permiten atribuir toda la diferencia a
las portadas ni explicar el origen de los 159 bloques restantes.

## Comprobación adicional del mini ultracompacto

Se repitió un ciclo de tres minutos con `--style pill --cycles 1 --leaks`.
Las 36 comprobaciones de ese intervalo y las dos del margen terminaron sin
incidencias de reproducción. Durante la inspección posterior se registró un
aviso de audio. No se detectaron raíces de portada o de imagen. En este caso
se contaron también los nombres de las clases, sin conservar direcciones ni
contenido de la memoria. Los 21 bloques señalados sumaban 672 bytes y figuraban
como `CryptKit::FEEKeyInfoProvider`. La carpeta `pildora` recoge las medidas
y el recuento en `clases.json`. Este dato corresponde solo a esta ejecución.
Se desconoce el tipo de los bloques de la sesión de media hora.

## Interpretación y límites

La mejora más clara es que las portadas anteriores se liberan sin reducir
la resolución. En la ventana minimizada, la memoria tras la limpieza quedó
estable. La mediana global aún creció ligeramente. Las vistas de letra y
cola necesitan más memoria en las últimas rondas que en las primeras. En la
cola, por ejemplo, se midieron 212,22 MB al principio, 230,95 MB en los ciclos
3 a 5 y 232,44 MB al final. Para comprobar si se estabiliza en sesiones más
largas conviene repetir la medición manteniendo una sola vista.

Se dispone de una sesión larga por versión. Las diferencias de potencia del
proceso no permiten predecir la autonomía del Mac. El perfil aislado y en
silencio permite comprobar el avance de las pistas, pero no descartar
microcortes audibles, probar la cuenta Premium ni confirmar la respuesta de
las teclas físicas. Conviene verificar esos tres puntos en uso normal antes
de distribuir la versión. No se modificó la instalación del usuario.

## Verificación y archivos

- Pasaron Clippy y la compilación de distribución. Las pruebas de Rust
  registraron 1.854 éxitos, 53 omisiones y cero fallos tras apartar
  temporalmente `locales/.DS_Store`. Se restauró el archivo de Finder.
  Siguen presentes avisos de las dependencias `souvlaki` y `block`.
- La prueba nativa de liberación pasó en las compilaciones de desarrollo
  y de distribución. El ejecutable de la app extraída del ZIP coincidió
  byte a byte con la copia firmada. Se validó la firma local con `codesign`.
- La carpeta `Antes` conserva la medición de referencia. Los archivos
  `comparacion.csv`, `cycles.csv` y `series.csv` permiten revisar los
  resultados por vista y ciclo. Los controles de reproducción y las
  inspecciones de memoria quedan en `states.csv`, `leaks.json`,
  `media.csv` y `events.csv`. Las coordenadas de las regiones visuales
  están en `pixels.csv`.
- El parche es incremental sobre el estado local al terminar la subfase 3.1.
  Incluye el cambio de la biblioteca, las pruebas y este documento.
