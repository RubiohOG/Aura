# Fase 3 · Pruebas de la app para Mac

## Qué se comprueba

- En una ventana de 760 × 480, verificar que el resultado principal de búsqueda incluya su botón de reproducción. En artista, álbum y lista sin descripción, comprobar que sea visible la primera canción. Las cabeceras recuperan su tamaño habitual al llegar a 640 puntos de alto. Una descripción o una fila adicional de acciones puede requerir desplazamiento.
- Probar el cambio entre el reproductor, el minirreproductor y la vista de letras, cola y carátula. Tras 2,5 segundos de inactividad se inicia la transición. Un menú, el foco de teclado o el arrastre de la barra mantienen visibles los controles correspondientes. El tiempo de espera se programa para el vencimiento. No se altera el reloj que sincroniza las letras.
- En la barra principal y el mini horizontal, comprobar que el botón ofrece reactivar el sonido a volumen cero. Revisar también el foco de teclado. El texto y el estado del icono tienen que coincidir.
- En Ajustes, comprobar la vista previa del icono a tres tamaños, la búsqueda por “Manual updates” y los créditos de Aeri. Esta variante se actualiza manualmente.
- La insignia Premium refleja la fuente de audio de la reproducción actual, incluida una copia guardada con esa calidad. No acredita por sí sola el estado de la suscripción ni una tasa de bits concreta.

## Pruebas locales

Ejecutar desde la raíz en macOS, con Rust, las herramientas de línea de comandos de Xcode, Python 3 y FFmpeg. Usar directorios nuevos para cada ejecución. El catálogo sintético de la fase 2 requiere una compilación de desarrollo. Las rutas públicas de la fase 1 pueden necesitar conexión.

```sh
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked
qa=$(mktemp -d)
python3 -B tools/phase2/views.py target/debug/ytm-rs "$qa/pages" artist records browse shelves offline social actions
python3 -B tools/phase2/views.py target/debug/ytm-rs "$qa/long" artist records browse shelves --long
python3 -B tools/phase1/check.py target/debug/ytm-rs "$qa/ui" controls cinema mini strip layout volume persist --reduced --covers
python3 -B tools/phase1/verify.py "$qa/ui/controls" "$qa/ui/cinema" "$qa/ui/mini" "$qa/ui/strip" "$qa/ui/layout" "$qa/ui/volume" "$qa/ui/persist"
```

Para las pruebas de rendimiento, dejar terminar las compilaciones antes de tomar las muestras. Usar el binario de la aplicación empaquetada. El inspector de memoria actúa después de tomar la última muestra. Puede interrumpir brevemente el proceso observado.

```sh
cargo build --release --locked
sh macos/rubioh.sh target/release/ytm-rs "$qa/paquete" --test-adhoc
app="$qa/paquete/Aura.app"
bin="$app/Contents/MacOS/ytm-rs"
python3 -B tools/phase3/artwork.py "$qa/native" --deps target/release/deps
python3 -B tools/phase3/media.py "$bin" "$qa/media"
for style in strip pill
do
    python3 -B tools/phase3/soak.py "$bin" "$qa/$style" --cycles 10 --style "$style" --leaks
    python3 -B tools/phase3/analyze.py "$qa/$style" "$qa/resultado-$style"
done
```

## Pruebas de Aura con el Llavero bloqueado

El paquete de ensayo local se crea en una carpeta nueva y no se instala. En macOS, ejecutar las siguientes pruebas con un binario de desarrollo y una aplicación anterior de confianza. Si se usa un directorio de compilación temporal, sustituir `target` por la ruta correspondiente.

```sh
qa=$(mktemp -d)
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
python3 -B tools/phase3/test_aura_sign.py
cargo build --locked
sh macos/rubioh.sh target/debug/ytm-rs "$qa/debug" --test-adhoc
python3 -B tools/phase3/rehearse.py /Applications/Aura.app "$qa/debug/Aura.app" --simulate-lock
```

El ensayo copia los paquetes a una carpeta temporal. Comprueba que se rechaza una copia alterada, abre Ajustes y revisa el cristal adaptativo, el modo inmersivo y la reducción de movimiento. La opción `--simulate-lock` usa una compilación de desarrollo con perfil desechable y audio silenciado. Comprueba la reproducción de un archivo AAC local, la recuperación de la cola en el segundo 13, el acceso a Cuenta desde el avatar y la persistencia del cierre de sesión al reiniciar. Finalmente restaura el paquete anterior en la carpeta temporal.

La simulación cubre los estados de la interfaz. Para demostrar la continuidad del permiso de macOS hace falta el siguiente ensayo con una identidad válida.

## Firma local con Apple Development

1. Revisar las identidades de firma locales con `security find-identity -v -p codesigning`. Si falta la identidad, iniciar sesión en Xcode con el propietario del Mac y preparar Apple Development con el equipo apropiado. La clave privada permanece en el Mac. [Cuenta de Apple y Xcode](https://developer.apple.com/help/account/basics/about-your-developer-account).
2. Guardar la huella pública del certificado y el identificador de equipo en `~/.config/aura/signing.env` con permisos `600`. Usar dos líneas, una con `RUBIOH_SIGN_IDENTITY=` seguida de los 40 caracteres hexadecimales y otra con `RUBIOH_TEAM_ID=` seguida de los 10 caracteres del equipo. Se admite el prefijo `export `. El empaquetador lee estos dos valores sin ejecutar el archivo. Si se usan variables de entorno, especificar las dos juntas. La clave privada permanece en el Llavero. Aura no lee esta configuración al ejecutarse.
3. Para la primera transición desde una firma ad hoc, preparar una compilación de prueba y la candidata de distribución. Las dos deben incorporar el ensayo del Llavero y tener binarios distintos. Reservar `--first-development` para esa primera transición. En actualizaciones posteriores, el empaquetador compara por defecto la versión nueva con `/Applications/Aura.app`. Con `--previous` se puede indicar otra versión firmada de referencia.

```sh
qa=$(mktemp -d)
cargo build --locked
cargo build --release --locked
sh macos/rubioh.sh target/debug/ytm-rs "$qa/primera" --first-development
sh macos/rubioh.sh target/release/ytm-rs "$qa/candidata" --previous "$qa/primera/Aura.app"
python3 -B tools/phase3/rehearse.py "$qa/primera/Aura.app" "$qa/candidata/Aura.app" --keychain
```

El control de identidad comprueba en ambas direcciones los [requisitos de firma de macOS](https://developer.apple.com/documentation/technotes/tn3127-inside-code-signing-requirements). El ensayo `--keychain` se ejecuta con el propietario disponible. La primera versión crea y lee un valor ficticio en una entrada exclusiva. La segunda lo lee y lo actualiza. Después de volver atrás, la primera comprueba el valor nuevo. El ensayo elimina la entrada de prueba y comprueba su ausencia. El éxito requiere `keychain_round_trip=true` y ningún aviso del Llavero durante esas operaciones.

## Instalación supervisada

La primera vez, Aura intenta migrar la sesión existente sin mostrar diálogos. Si la entrada pertenece a una firma anterior y macOS deniega la lectura, abrir Cuenta y usar “Try again”. Para la entrada de sesión “ytm-rs” solicitada por Aura basta con “Allow” una vez. Si se cancela, la sesión original se conserva. No autorizar solicitudes de origen desconocido. [Permisos del Llavero](https://support.apple.com/es-es/guide/keychain-access/kyca1243/mac).

Aura crea una clave independiente de 32 bytes por perfil en el Llavero de inicio de sesión. Cifra la sesión con XChaCha20-Poly1305 y un nonce aleatorio de 24 bytes por escritura. Guarda el resultado en `google-session.enc` con permisos `0600` mediante sustitución atómica. Durante la migración comprueba que puede recuperar la clave y descifrar el archivo antes de retirar la copia anterior. La marca `google-session.format` impide recuperar una sesión antigua si desaparece el archivo. Si macOS deniega borrar la entrada anterior, Aura la ignora y vuelve a intentar eliminarla al cerrar sesión.

En el siguiente arranque, con el Llavero desbloqueado, Aura lee la clave una vez y conserva el cifrador en memoria hasta cerrar sesión o salir de la aplicación. La renovación normal solo actualiza el archivo cuando hay cambios. Si falta la clave o falla la autenticación del archivo, Aura abre con acceso limitado y conserva el archivo. El cifrado protege el archivo por separado. Un proceso que controle Aura mientras esté abierta podría acceder a la sesión en memoria.

Conservar la versión instalada hasta superar todas las comprobaciones. Ensayar por separado la autorización inicial desde una copia ad hoc y la denegación de acceso a una copia con identidad ajena, siempre con datos de prueba. Si hay un cierre pendiente, una versión antigua que desconozca `google-session.pending` podría recuperar una sesión cerrada. La vuelta atrás debe respetar esa marca.

Instalar la candidata validada cuando Rubioh esté disponible. La primera transición puede requerir autorización en macOS. Una cancelación debe dejar la acción pendiente hasta pulsar “Try again” en Cuenta. El punto ámbar del avatar indica una operación pendiente. Los intentos automáticos se realizan al recuperar el foco y durante el ciclo de renovación, sin abrir diálogos.

### Renovación automática cada diez minutos

1. Ejecutar `cargo test --locked keychain`. La prueba de permiso puntual simula 144 cambios de cookies y comprueba que se guarda la última sesión sin una sola operación adicional en el Llavero. Para probar una clave real desechable sin acceder a una cuenta, ejecutar también `cargo test --locked --bin ytm-rs webmusic::keychain::tests::native_keychain_round_trip -- --ignored --exact`. Otra prueba comprueba la política de diálogos de macOS sin leer credenciales.
2. Verificar el inicio con la cuenta activa mediante la respuesta de YouTube Music. Un arranque con acceso limitado omite la renovación y no sirve para validar este caso.
3. Sin reiniciar Aura ni pulsar “Try again”, observar dos ciclos consecutivos del temporizador posteriores al arranque. Confirmar dos eventos `Google session refresh completed` separados por unos diez minutos y cero solicitudes de contraseña durante las operaciones automáticas. Cualquier aviso durante la renovación implica que la prueba ha fallado.
4. Comprobar al menos una escritura con `Google session encrypted file updated` y un nuevo arranque con la misma cuenta, canal y preferencias. Si Google no cambia la sesión, dejar la escritura pendiente de validar. No registrar ni compartir el contenido de la sesión.
5. Anotar la hora de arranque de macOS con `sysctl -n kern.boottime`. Tras guardar el trabajo y reiniciar el Mac, iniciar sesión en macOS y abrir Aura. Confirmar que cambió la hora de arranque, que el registro pertenece a esa nueva ejecución y que incluye `Google session restored from encrypted file` y `account has Premium: true` sin intervenciones ni operaciones pendientes. Abrir la aplicación dos veces durante el mismo arranque solo prueba la persistencia entre procesos.

Para comprobar el perfil local, usar `python3 -B tools/phase3/session_check.py` tras abrir Aura. Añadir `--two-cycles` para exigir tres renovaciones separadas por dos intervalos de unos diez minutos. Usar `--after-reboot` en la nueva ejecución para exigir que la marca de migración sea anterior al arranque y el registro sea posterior. El informe solo usa metadatos del archivo y eventos concretos del registro. La ausencia de diálogos se comprueba por separado en macOS.
