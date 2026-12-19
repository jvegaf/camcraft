
## Introducción y planteamiento del proyecto

En este vídeo vamos a ver el proceso completo para fabricar placas de circuito impreso a doble cara utilizando máquinas CNC de bajo coste que pueden conseguirse en el mercado por algo menos de 200 euros.

Vamos a utilizar el software **FlatCAM** y **Candle**, aunque no es necesario que tengáis conocimientos previos de estas herramientas porque vamos a ver el proceso completo de principio a fin. Durante el vídeo os voy a enseñar algunos de los trucos que he aprendido estos años, que creo que os van a servir para conseguir resultados más profesionales y evitar algunos de los errores más comunes que suelen terminar en placas mal acabadas o directamente inservibles.

La placa que vamos a fabricar en este vídeo es parte de un proyecto en el que estoy trabajando ahora mismo. Es una placa con una forma peculiar que combina componentes de agujero pasante y SMD, y creo que va a ser un buen ejemplo para hablar de los problemas más comunes que nos van a surgir cuando nos enfrentamos a este tipo de placas.

Vamos a empezar viendo cómo se crean los programas **G-code** en FlatCAM, que son esencialmente los programas de mecanizado que ejecutaremos más adelante en nuestra máquina CNC.

---

## Cara superior: limpieza de cobre y generación de geometría

Lo primero que vamos a hacer es generar los programas de mecanizado de la cara superior de nuestra placa. Para eso, vamos a empezar cargando el fichero **Gerber** con la definición del cobre superior. Vemos cómo FlatCAM representa en color verde las áreas de cobre que queremos preservar en la placa y en color blanco las áreas de cobre que vamos a querer eliminar.

Para ello vamos a utilizar la herramienta de **limpieza de cobre** que trae incorporada FlatCAM, en la que tenemos que rellenar una serie de parámetros:

* **Diámetro de corte de la herramienta:** hay muchas herramientas disponibles en el mercado. De las más típicas son unas fresas con forma de V y una sección plana en el lateral, pero estas fresas tienen muy mal rendimiento. Hoy vamos a utilizar una fresa cónica cuya punta tiene **0.1 mm** de diámetro y un ángulo de **20 grados**. Sin embargo, no tenemos que introducir aquí el diámetro de la punta, sino el **diámetro efectivo de corte** de la herramienta, que va a depender de la profundidad de corte: cuanto mayor sea la profundidad de corte, mayor será el área de nuestra herramienta que entra en contacto con la superficie de la placa.
* Para hacer este cálculo, FlatCAM tiene una calculadora en la que introducimos el diámetro de la punta (**0.1 mm**), el ángulo (**20 grados**) y la profundidad de corte (**0.1 mm**). Vemos cómo FlatCAM nos calcula un diámetro efectivo de corte de **0.135 mm**. Volvemos a la herramienta de limpieza de cobre, introducimos **0.135 mm** y añadimos la herramienta.

* **Superposición (*overlap*):** las áreas de cobre que queremos eliminar normalmente tienen distancias superiores a esos **0.135 mm**, por lo que la fresa tendrá que hacer varias pasadas por las mismas zonas. Cuanto mayor sea el porcentaje de superposición, más pasadas hará la fresa y más lento será el programa de mecanizado; si lo reducimos, habrá menos pasadas, pero cabe la posibilidad de que queden áreas de cobre sin eliminar por completo. Vamos a utilizar un valor del **60 %**.
* **Método:** es el algoritmo que utiliza FlatCAM para generar los trazados de la geometría. Usaremos el método **estándar**.
* **Margen:** determina la cantidad de cobre que FlatCAM va a eliminar por fuera de los márgenes de la placa. No queremos eliminar cobre por fuera, así que indicamos **0** y hacemos clic en **generar geometría**.

### Limpieza de artefactos en geometrías no convexas

FlatCAM representa en rojo los trazados que seguirá la fresa para eliminar el cobre entre las pistas. Además, vemos que ha generado un par de artefactos no deseados a los lados de la placa debido a que su geometría es **no convexa** (no tendréis este problema si vuestra placa es cuadrada o rectangular, que es lo más habitual).

Para eliminar estos artefactos:

1. Entramos en el modo de **edición de la geometría**.
2. Hacemos clic en cada una de las áreas de la geometría que queremos eliminar.
3. Pulsamos la tecla **Suprimir**.

---

## Cara superior: paso a 3D

Una vez lista la geometría, pasamos del plano bidimensional al espacio tridimensional:

* **Profundidad de corte:** debe coincidir con la introducida en la calculadora para hallar el diámetro efectivo de corte. Tiene que ser al menos el doble del espesor de cobre de la placa. Aumentarla reduce la precisión por mayor contacto, mientras que reducirla en exceso puede dejar bordes irregulares o cobre sin eliminar que cause cortocircuitos entre pistas. Un buen valor intermedio es **0.1 mm**.
* **Distancia de viaje:** distancia a la que se mueve la fresa respecto a la placa entre trazados. Con **1 mm** es suficiente.
* **Velocidad horizontal y vertical:** las fresas típicas en V con sección plana lateral tienen mal rendimiento y suelen romperse rápido por encima de **40–45 mm/min**. Con la fresa cónica podemos usar una velocidad horizontal de **120 mm/min**, pero en la aproximación vertical (eje Z) debemos tener cuidado para no partir la punta al tocar el cobre: usamos **25 mm/min**.
* **Velocidad de giro del husillo:** configurada a máximas revoluciones (por ejemplo, **1000** según la configuración indicada).

Generamos el programa CNC y vemos en azul el trazado 3D en FlatCAM, junto con una estimación de tiempo de unos **55 minutos**.

### Marco de cuatro taladros para doble cara

Antes de enviar el programa a la máquina, creamos un marco de **cuatro taladros simétricos** respecto a un eje para alinear la cara inferior al darle la vuelta a la placa:

1. Abrimos la herramienta de **doble cara** en FlatCAM.
2. Seleccionamos el eje de simetría: el **eje X**.
3. Seleccionamos el origen de simetría (punto de referencia): como la placa está centrada en X e Y, el centro es el punto **(0, 0)**. Hacemos clic y pulsamos **añadir**.
4. Indicamos el diámetro de la broca: debe ser lo más fina posible. Usamos **0.3 mm** (hasta **0.5 mm** puede funcionar; por encima, el error de alineación en la cara inferior sería demasiado grande).
5. Introducimos las coordenadas de los puntos superiores del marco (un rectángulo de **5 cm** de ancho por **4 cm** de alto): hacemos clic en **(-25, 20)** y añadimos, y luego en **(25, 20)** y añadimos. Deben quedar fuera de la zona de pistas.
6. Creamos el fichero **Excellon** con los cuatro taladros y lo convertimos a programa CNC en 3D:

* **Profundidad de taladro:** **2.5 mm** (al ir la placa suspendida sobre soportes, hay margen sin dañar la cama de la CNC).
* **Distancia de viaje:** **1 mm**.
* **Velocidad vertical (eje Z):** **25 mm/min** (conviene que sea lo más baja posible en brocas finas, como las de **0.3–0.305 mm**).
* **Velocidad de giro:** máxima.

---

## Cara inferior: reflejo en el eje X, taladros y recorte del borde

### Reflejo de ficheros Gerber y Excellon

Para la cara inferior, cargamos su fichero **Gerber** de cobre y el fichero **Excellon** de taladros. Como vamos a girar la placa respecto al **eje X**, reflejamos ambos objetos en torno al eje X con el origen en **(0, 0)** mediante la herramienta de doble cara y pulsamos **reflejar**.

Después repetimos el mismo flujo que en la cara superior (geometría de limpieza de cobre y paso a 3D con los mismos parámetros, que quedan en la descripción del vídeo).

### Programas de taladros por diámetro y mecanizado de agujeros grandes

El fichero Excellon incluye taladros de **0.5 mm**, **0.7 mm**, **1 mm** y **3 mm**. Al generar un único programa, se inserta un cambio de herramienta entre diámetros. Para mayor control:

* Generamos programas CNC separados para cada diámetro (**0.5 mm**, **0.7 mm** y **1 mm**) usando **2.5 mm** de profundidad, **1 mm** de distancia de viaje, **25 mm/min** en Z y máxima velocidad de giro.
* El taladro de **3 mm** lo mecanizaremos con una broca de **1 mm**: seleccionamos el agujero de **3 mm** en la tabla de herramientas del Excellon, indicamos la broca de **1 mm** en utilidades y pulsamos **mecanizar agujeros** (ocultando la capa Excellon para ver el trazado). Al llevar movimiento en el plano XY, fijamos **25 mm/min** de velocidad horizontal y vertical, **2.5 mm** de profundidad, **1 mm** de viaje y velocidad máxima de giro.

### Recorte del contorno y puentes manuales

Abrimos la herramienta de **recorte** en FlatCAM tomando como referencia el Gerber de cobre inferior, con broca de **1 mm**, profundidad de corte de **2.5 mm** y **múltiples alturas desactivado** (una sola pasada). Configuramos puentes de sujeción de **2 mm** de ancho (uno a la izquierda y otro a la derecha).

Si al generar la geometría aparecen formas incorrectas por la geometría no convexa de la placa:

1. Elimina la geometría generada.
2. Carga el fichero Gerber que contiene solo el borde de la placa, ve a **editar → convertir** para pasarlo a geometría, entra en edición de geometría, borra el trazado interior y guarda.
3. Vuelve a la herramienta de recorte con broca de **1 mm**, añade los dos puentes de forma **manual** a izquierda y derecha y haz clic derecho para cerrar la geometría.
4. Genera el programa 3D con **1 mm** de diámetro, **2.5 mm** de profundidad (múltiples alturas activado, para hacer pasadas de 0,2 mm de profundidad), **1 mm** de distancia de viaje, **120 mm/min** en horizontal y vertical y máxima velocidad de giro.

---
