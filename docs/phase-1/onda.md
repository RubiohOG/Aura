# Onda y los artistas de Discover en macOS

## Ventana principal

En el perfil oscuro de Rubioh el menú y el buscador empiezan a 16 pt del borde superior. El reproductor, el menú y la cola o la letra dejan 16 pt en el borde exterior. La distancia entre los paneles y el reproductor también es de 16 pt. El contenido se desplaza por debajo del cristal sin sobresalir por la parte inferior. Al llegar al final de Discover, la última fila queda al alcance del puntero.

## Cómo se eligen los artistas

**On Repeat** muestra hasta cinco artistas. El historial remoto aporta hasta 100 temas distintos en orden de escucha. Cada tema contribuye una vez a cada artista acreditado con un identificador válido. Si varios artistas empatan, se conserva su orden de aparición. La selección de canciones de Recently Played es independiente.

Para una primera calibración se usa la suma de tres señales. El índice de la canción más reciente empieza en cero.

| Señal | Cálculo | Peso |
| --- | --- | --- |
| Temas distintos del artista | temas / (temas + 2) | 45 % |
| Posición más reciente | 10 / (10 + índice) | 35 % |
| Escuchas válidas del Mac | escuchas / (escuchas + 5) | 20 % |

El recuento local considera las últimas 100 reproducciones de la cuenta y el canal activos. Aplica la misma regla de duración que el historial y se calcula en el hilo de SQLite, sin guardar datos nuevos. Se omite al desactivar el historial local o al ocultar contenido explícito. Si la petición remota falla, el respaldo conserva hasta 20 temas válidos distintos. Una respuesta vacía de YouTube Music se respeta.

Si faltan habituales, **Your Artists** completa la lista con artistas seguidos y los identifica con **Following**. **Recommended for You** recorre las sugerencias visibles de Inicio en orden, excluye las secciones personales de reescucha y acceso rápido y aprovecha las novedades antes de ordenarlas por afinidad. Puede incluir conocidos que no estén en la primera lista. Cada identificador aparece una sola vez. Si faltan candidatos se muestran las filas disponibles.

Los paneles comparten el desplazamiento de la página. Con menos de 440 pt útiles se apilan. Se reutilizan las imágenes disponibles y los colores del reproductor. Cada panel puede solicitar un retrato para la primera fila que carece de él cuando está visible, salvo en modo sin conexión o con historial de respaldo. Las demás filas pueden mostrar la carátula de una canción.

## Icono

El original es `assets/icon/onda.svg`. Tras editarlo, ejecuta `swift macos/rubioh-icon.swift --sidebar` antes de compilar para actualizar la imagen que muestra la aplicación. El empaquetador genera las versiones del icono de macOS desde el mismo original. La elección de un icono alternativo se conserva y la marca del menú sigue siendo Onda.

## Comprobaciones reproducibles

Desde la raíz del proyecto, elige directorios de salida nuevos. Las pruebas de ventana usan perfiles independientes, audio silenciado y datos de prueba. Los botones nativos de macOS quedan fuera de las capturas internas.

```sh
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --release --locked
sh macos/rubioh.sh target/release/ytm-rs target/onda-mac
bin="target/onda-mac/YT Music by Rubioh.app/Contents/MacOS/ytm-rs"
codesign --verify --deep --strict "target/onda-mac/YT Music by Rubioh.app"
python3 -B tools/phase1/check.py "$bin" target/onda-checks \
  grid following artists narrow navigation --reduced --covers
python3 -B tools/phase1/verify.py target/onda-checks/{grid,following,artists,narrow,navigation}
```

La prueba `grid` comprueba los bordes de la ventana con paneles abiertos, cerrados y superpuestos. `following` simula tres habituales y dos artistas seguidos, pliega y abre el menú y arrastra el borde lateral. `artists` abre la ficha de la última recomendación. Las pruebas de Rust pulsan por separado las diez filas y comprueban su destino.

Para repetir la comparación breve de consumo en cada versión, sustituye la carpeta de resultados por otra nueva y usa el mismo ejecutable de prueba para cada conjunto de modos.

```sh
python3 -B tools/phase1/measure.py "$bin" target/onda-energia \
  discover-glass discover-wide discover-lyrics full-art full-queue \
  full-quiet-lyrics mini strip-quiet hidden --recommended --rounds 1 --seconds 15
```

El ensayo usa una pista local silenciada y las tres opciones de Apariencia activadas. Los datos de potencia de CPU son una estimación del proceso. Para estudiar diferencias pequeñas conviene repetir con más rondas y ventanas de observación más largas.
