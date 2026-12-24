# Reutilización experimental del desenfoque de la barra

El experimento está desactivado por defecto. Se limita al cristal adaptativo de la barra inferior de la ventana principal en macOS con Glow. En una compilación de prueba, usa `YTM_RUBIOH_GLASS=adaptive` y alterna `YTM_EXPERIMENTAL_BAR_REUSE` entre `0` y `1` al arrancar. La opción solo afecta a ese proceso. El registro confirma la activación con `experimental playback bar reuse enabled`.

## Cuándo se puede reutilizar

1. Se mantienen los bloqueos durante el desplazamiento, la pulsación de botones, las transiciones y la carga. El movimiento del puntero por sí solo permite examinar el fondo.
2. Al terminar el dibujo de egui se localiza la barra en el orden de pintado. Se compara lo que puede aparecer detrás, incluido el margen de muestreo del desenfoque. Las capas que se dibujan encima de la barra quedan fuera de la comparación.
3. Las modificaciones de texturas, las imágenes externas y las operaciones de dibujo que no se pueden verificar fuerzan el cálculo en vivo. También se comprueban la región real de la GPU, la escala y el tamaño de la ventana.
4. Se conserva solo la última lista de formas relevantes. La textura del cristal es la que ya utilizaba Aura. Se mantiene la renovación periódica en el siguiente dibujo natural, sin temporizadores adicionales.

## Cómo comprobarlo

Prueba el mismo ejecutable con el interruptor apagado y encendido, con perfiles aislados e idénticos. Alterna el orden. Mide por separado el reposo, el puntero sobre una lista estable, el desplazamiento a intervalos y el continuo. Compara los FPS y el intervalo máximo entre dibujos además del trabajo de CPU y GPU.

En una ejecución independiente, activa las trazas de `ytm_rs::ui::glass_bar` y `ytm_rs::shader`. Los mensajes `bar blur: live`, `refresh` y `reuse` distinguen el cálculo continuo, la actualización de la textura y su reutilización. `bar scene: unverified` indica que se ha descartado la reutilización. Comprueba los píxeles de la barra con el reproductor pausado en el mismo punto y revisa las transiciones de carátula, panel y tamaño. Las lecturas de píxeles de la GPU deben quedarse fuera de las mediciones de rendimiento.
