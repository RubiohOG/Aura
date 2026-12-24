# macOS · páginas de Onda

El alcance son las trece vistas aprobadas, incluidas las dos variantes de la ficha de artista.
La biblioteca, la cola y la sesión conservan sus fuentes de datos. Los nombres, las fechas,
los recuentos y las fotografías de ejemplo de las maquetas no son contenido de la aplicación.

## Plan de trabajo y aceptación

1. **2.1 · Base compartida.** Respetar los 16 pt externos y la anchura útil que deja la cola.
   Reutilizar la textura de degradado, las miniaturas, los controles de reproducción, la
   navegación por teclado y los menús. El cristal toma el color de la pista en reproducción.
2. **2.2 · Artista, álbum y lista (01, 02, 03 y 13).** Foto panorámica con controles legibles,
   canciones, discografía y artistas afines. Mantener el acceso a todos los estantes y sus
   continuaciones. Portada y canciones en paralelo para el álbum, cabecera propia para la
   lista. Conservar selección, orden, arrastre, filtros, edición, descargas y cola.
3. **2.3 · Explorar y resultados (04 y 07).** Destacados a partir de contenido disponible,
   géneros, novedades, resultado principal y canciones. Mantener los ámbitos de búsqueda,
   las correcciones y el acceso a resultados ampliados.
4. **2.4 · Biblioteca (05, 06, 08 y 09).** Cuadrícula de portadas grandes y retratos,
   cabecera de Me gusta, filtros, ordenación y accesos a las otras pestañas.
5. **2.5 · Descargas, ajustes y escucha compartida (10, 11 y 12).** Progreso y música
   local, grupos de preferencias con previsualización, cola y participantes respetando
   los permisos de la sesión.
6. **2.6 · Validación.** Ventanas anchas y estrechas, cola acoplada y flotante, contenido
   ausente, textos largos, navegación y reproducción. Comparar huella física, CPU y energía
   con la base en el mismo Mac usando perfiles de prueba aislados. Compilar, ejecutar
   Clippy y pruebas, comprobar el paquete firmado y revisar capturas nativas.

La ruta alternativa del tema original sigue disponible con `YTM_RUBIOH=0`. Las verificaciones
locales no requieren credenciales. Los controles que dependen de la cuenta o del catálogo
aparecen según los permisos y los datos recibidos.

## Decisiones de interfaz

- Las fotos panorámicas aprovechan las proporciones de la imagen decodificada. El degradado reutiliza una textura de 2 × 2. La cabecera de la lista ajusta su altura al título, la descripción y los botones que hayan cabido.
- La ficha de artista se divide a partir de 808 pt útiles y la de álbum a partir de 810 pt. El panel de escucha compartida pasa a dos columnas a partir de 890 pt. La cola, la barra lateral y el zoom se descuentan antes de elegir la distribución.
- Explorar usa las listas y las novedades recibidas. Si un artista acreditado en las primeras novedades tiene retrato en la biblioteca, se le puede destacar. En su ausencia aparece otro elemento del catálogo. Los géneros siguen usando los identificadores y colores recibidos.
- En la búsqueda solo se ofrecen filtros para categorías con contenido o con resultados pendientes. Se conservan las pestañas de cuenta y el acceso a más resultados. Las listas de canciones siguen construyendo únicamente las filas visibles.
- El buscador de Biblioteca combina las palabras del título y de los créditos sin distinguir entre mayúsculas y minúsculas ni exigir tildes. Las listas conservan las opciones de fijar y ocultar. El filtro **With downloads** indica al menos una canción del disco en el índice local. **On saved albums** cruza los artistas y los créditos mediante identificadores.
- En Descargas, el tamaño se suma durante la lectura habitual de los archivos. Si se guarda otra canción, el dato se oculta hasta el siguiente recuento. El progreso muestra las operaciones reales disponibles, incluida la cancelación.
- Ajustes conserva el buscador y todas las categorías. La vista previa se alimenta de la canción en reproducción. La portada compartida y la lista de próximos temas en una sala usan la cola del reproductor. Los cambios de pista y los permisos pasan por la sesión existente.
- Las fechas de incorporación y las fotos de los participantes requieren datos que la aplicación no recibe. Se muestran los metadatos disponibles. La insignia Premium mantiene su comprobación de calidad.

## Comprobaciones reproducibles en macOS

Cada ejecución usa una carpeta de resultados nueva. Para las vistas de una biblioteca de ejemplo se necesita la compilación de desarrollo. Las carátulas predeterminadas están incluidas en el repositorio. La opción `--art` permite usar un directorio con las imágenes de prueba de las maquetas.

```sh
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked
python3 -B tools/phase2/views.py target/debug/ytm-rs target/fase2-vistas \
  artist records browse shelves offline social actions
python3 -B tools/phase2/views.py target/debug/ytm-rs target/fase2-textos \
  artist records browse shelves --long
python3 -B tools/phase1/check.py target/debug/ytm-rs target/fase2-regresion \
  grid following artists narrow navigation controls cinema mini strip layout routes --reduced --covers
python3 -B tools/phase1/verify.py target/fase2-regresion/{grid,following,artists,narrow,navigation,controls,cinema,mini,strip,layout,routes}
```

Las capturas de desarrollo usan un perfil de prueba, un servidor de carátulas en la dirección local y audio silenciado. La sala de prueba usa canales en memoria. Las visitas `sample-*` requieren una compilación de desarrollo y quedan fuera de la aplicación distribuida. Las rutas públicas y la navegación con consultas reales dependen de la conexión a YouTube Music.

Para empaquetar y medir se usa el ejecutable firmado. La ruta de salida del paquete debe estar libre.

```sh
cargo build --locked --release
sh macos/rubioh.sh target/release/ytm-rs target/fase2-mac
bin="target/fase2-mac/YT Music by Rubioh.app/Contents/MacOS/ytm-rs"
python3 -B tools/phase1/measure.py "$bin" target/fase2-mediciones \
  downloads discover-glass discover-wide discover-lyrics full-art full-queue \
  full-quiet-lyrics mini strip-quiet hidden page-explore page-search page-settings \
  --recommended --rounds 1 --seconds 15
```

Cada prueba comprueba que el audio haya arrancado y que se haya abierto la vista esperada. La prueba en segundo plano comprueba el motor de audio y el renderizador sin mostrar una ventana. Las rondas de medidas se ejecutan de una en una.

## Resultados en el Mac de desarrollo

La validación de la fase 2 se ejecutó en un Mac con M5 Pro y 24 GiB. Las dos compilaciones se midieron por separado. Se usaron perfiles temporales, OpenGL, reproducción local silenciada y las tres opciones de Apariencia activas. La versión anterior corresponde a Onda antes del rediseño de las páginas.

Cada celda recoge el valor anterior y el de la fase 2. La memoria es la mediana de la huella física del proceso, en MB decimales. La CPU se expresa como porcentaje de un núcleo. La potencia se estima con el contador de energía del proceso. Cada modo tiene una ronda de 15 segundos tras otros 15 de calentamiento. Las diferencias pequeñas pueden deberse a la variabilidad entre ejecuciones. No se midió autonomía real de la batería.

| Vista | Memoria (MB) | CPU (%) | Potencia estimada (mW) |
| --- | ---: | ---: | ---: |
| Explorar | 209,2 → 217,8 | 3,78 → 3,96 | 17,3 → 17,0 |
| Búsqueda | 220,9 → 222,8 | 4,10 → 4,11 | 16,2 → 17,9 |
| Ajustes | 221,4 → 218,0 | 4,92 → 4,55 | 20,5 → 19,6 |
| Descargas | 219,4 → 215,4 | 4,19 → 4,04 | 16,1 → 17,8 |
| Discover | 218,4 → 217,3 | 4,27 → 4,05 | 15,5 → 17,7 |
| Discover amplio | 225,7 → 226,4 | 4,16 → 4,28 | 16,7 → 15,9 |
| Discover con letra | 216,7 → 218,3 | 4,12 → 4,17 | 15,7 → 15,7 |
| Pantalla completa con portada | 225,5 → 225,1 | 4,47 → 6,33 | 40,8 → 22,8 |
| Pantalla completa con cola | 226,1 → 228,5 | 7,14 → 7,18 | 28,2 → 29,2 |
| Pantalla completa con letra | 228,7 → 224,4 | 8,23 → 8,14 | 33,5 → 36,0 |
| Mini de píldora, fuera de pantalla | 105,3 → 107,6 | 1,83 → 2,08 | 12,4 → 8,5 |
| Mini de franja, parcialmente visible | 191,5 → 194,9 | 2,95 → 2,88 | 11,6 → 11,7 |
| En segundo plano | 91,1 → 91,3 | 1,38 → 1,26 | 7,3 → 6,8 |

Explorar y Búsqueda cargaron el catálogo público sin sesión. Ajustes abrió la categoría Cuenta. Los demás modos utilizan las pistas y las carátulas del banco de pruebas. Los valores corresponden a este equipo y a esas vistas. No permiten comparar directamente con un navegador.

### Lectura de las mediciones

- **Explorar** registra el mayor incremento de memoria, 8,5 MB. Se observaron tres imágenes de 544 × 544 en su caché. Los destacados muestran más superficie de imagen. El catálogo público puede variar entre peticiones.
- **Portada a pantalla completa.** En la primera medición de referencia la CPU y la potencia cambiaron de forma marcada a mitad de la muestra. En una segunda ejecución con los dos paquetes se registraron 228,7 → 226,9 MB, 5,65 → 6,24 % de CPU y 26,2 → 23,6 mW. Conviene contrastar estos datos con mediciones más largas antes de atribuir una diferencia a la interfaz.
- **Corrección de las mediciones del mini.** Las dos filas históricas tienen distinta visibilidad. AppKit dejó la píldora completamente fuera de la pantalla y la franja con 40 pt visibles. Por tanto, los 87,4 MB de diferencia no permiten comparar los dos diseños. Véanse [el diagnóstico y las mediciones con la misma visibilidad](mini.md).

### Comprobaciones de entrega

- Pasaron Clippy con avisos tratados como errores y las pruebas de Rust. Se ejecutaron 1.845 pruebas y quedaron 53 omitidas por el conjunto de pruebas.
- La aplicación de desarrollo superó 20 rutas y 10 escenarios de regresión. Las vistas de la fase 2 añadieron 42 capturas con estado comprobado. También se inspeccionaron nombres largos, arte ausente y la vuelta a la interfaz original o clara.
- El paquete para Apple Silicon se firmó localmente. Tras descomprimirlo, `codesign --verify --deep --strict` validó la firma y se comparó el ejecutable con el original del paquete. Se usó el binario extraído para las mediciones de la fase 2.
- Los permisos de cuenta y de Premium quedan pendientes de una sesión personal. La sala de escucha y la descarga en curso se mostraron con datos de prueba. No se sustituyó la aplicación instalada ni se envió actividad de escucha al historial de la cuenta.
