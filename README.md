# gaussOs-lab · 0.2.0

Variante experimental de [gaussOs](https://github.com/Karlo1938/gaussOs) para
x86_64. Parte del commit [7923b57](https://github.com/Karlo1938/gaussOs/commit/7923b570cfbe5081a0022021299b66be25dd5c5f).
El núcleo y el cargador UEFI se compilan en Rust sin biblioteca estándar ni
dependencias externas.

## Probar la consola en Windows

Abre PowerShell en la raíz del proyecto y ejecuta `cargo sim` con Rust estable
para x64 MSVC. El simulador comparte el intérprete, el asignador de páginas y los
archivos en RAM con el núcleo. Usa la entrada y salida de Windows, identifica la
CPU del equipo y sustituye la memoria física por un bloque local.

Prueba esta sesión. El segundo espacio tras `nota` en la línea de `append`
pertenece al contenido.

```text
help
cpu
mem
write nota Hola
append nota  mundo
mv nota saludo.txt
cat saludo.txt
ls
mem
rm saludo.txt
mem
halt
```

`cat` devuelve `Hola mundo`. El archivo ocupa una página hasta que se borra.
**Los archivos solo viven durante la sesión.** El sistema no accede al disco
del equipo para almacenar su contenido.

| Comandos | Función |
| --- | --- |
| `help`, `version` | Mostrar la ayuda y la versión. |
| `cpu`, `mem` | Consultar la CPU y la disponibilidad de páginas. |
| `ls`, `cat nombre` | Listar archivos con su tamaño o mostrar el contenido. |
| `write nombre texto`, `append nombre texto` | Sustituir o añadir texto. Ambos crean el archivo si falta. |
| `mv origen destino`, `rm nombre` | Renombrar sin sobrescribir o liberar el archivo. |
| `echo texto`, `clear`, `halt` | Imprimir, limpiar la terminal o detener la sesión. |

Se aceptan líneas de hasta 160 caracteres ASCII imprimibles. Los nombres admiten
hasta 24 letras, dígitos, puntos, guiones y guiones bajos. Cada archivo admite
4096 bytes. No hay directorios. La consola serie admite retroceso y Ctrl+U para
cancelar una línea. Una línea que excede el límite se descarta completa.

## Arrancar el núcleo en QEMU

Con el destino `x86_64-unknown-uefi` de Rust disponible, ejecuta en PowerShell

```powershell
.\scripts\build.ps1
```

Se genera `target/esp/EFI/BOOT/BOOTX64.EFI`. Para arrancarlo usa QEMU x86_64
y una imagen completa de OVMF x64 sin Secure Boot. Ajusta la ruta al firmware
en el ejemplo.

```powershell
qemu-system-x86_64 -m 256M -bios "C:\firmware\OVMF.fd" -drive "format=raw,file=fat:target/esp,readonly=on" -serial stdio -monitor none -debugcon file:target/debug.log -net none
```

El primer mensaje aparece en la pantalla UEFI. Espera al indicador `gauss> `
en la **terminal donde lanzaste QEMU** y escribe allí. La consola usa COM1 por
sondeo. Los diagnósticos del núcleo se envían a `target/debug.log`. Tras `halt`
la CPU se detiene y puedes cerrar la ventana de QEMU.

## Cómo funciona

- [Arranque](src/boot/mod.rs). Obtiene el mapa en un búfer de 64 KiB, reintenta
  si cambia la clave y abandona los servicios UEFI. Busca RAM convencional
  contigua a partir de 1 MiB y descarta regiones protegidas o de ejecución UEFI.
- [Memoria](src/kernel/memory.rs). El núcleo conserva el mapeo identidad inicial.
  Administra 32 páginas de 4 KiB mediante un mapa de bits y limpia cada página
  antes de reutilizarla. Este bloque de 128 KiB se dedica al sistema de archivos.
- [Archivos](src/kernel/ramfs.rs). Cada archivo ocupa una página. El directorio
  guarda su nombre y longitud. Las escrituras que exceden el límite conservan
  los datos anteriores.
- [Consola](src/kernel/shell.rs). Ejecuta los comandos sobre el mismo estado
  durante toda la sesión. [COM1](src/arch/serial.rs) y el
  [editor de línea](src/kernel/input.rs) gestionan la entrada del núcleo.

## Comprobar cambios

```powershell
cargo fmt --check
cargo clippy --locked -- -D warnings
cargo clippy --locked --target x86_64-pc-windows-msvc --all-targets -- -D warnings
cargo test-host
```

Las pruebas usan memoria local y servicios de firmware simulados. La ejecución
en una máquina virtual comprueba además la entrada UEFI, la RAM física y COM1.

## Referencias

- [Destino UEFI de Rust](https://doc.rust-lang.org/rustc/platform-support/unknown-uefi.html)
- [UEFI 2.9 A, secciones 2.3.4, 4 y 7](https://uefi.org/sites/default/files/resources/UEFI_Spec_2_9_A_final_Aug29.pdf)
- [Registros de la UART 16550](https://git.ti.com/cgit/android/kernel/tree/include/uapi/linux/serial_reg.h?id=b481cd614952533a8042f2ee707fd8ecc912c56b)
- [Opciones de QEMU](https://www.qemu.org/docs/master/system/invocation.html) y [discos FAT virtuales](https://www.qemu.org/docs/master/system/images.html)
