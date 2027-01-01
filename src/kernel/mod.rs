#[cfg(any(test, target_os = "uefi"))]
mod input;
pub mod memory;
mod ramfs;
mod shell;

pub use shell::Shell;
pub const LINE_LIMIT: usize = 160;

#[cfg(target_os = "uefi")]
use crate::{arch, boot::MemoryMap};

#[cfg(target_os = "uefi")]
pub fn run(memory: MemoryMap<'_>) -> ! {
    use core::fmt::Write;
    use memory::{CAPACITY, Frame, Pool};

    let Some(mut port) = arch::Serial::open() else {
        arch::log(format_args!("COM1 no disponible\n"));
        arch::halt();
    };
    let pages = memory.conventional_pages();
    let Some(base) = memory.pool_base(CAPACITY) else {
        let _ = writeln!(port, "No hay RAM contigua para el sistema de archivos");
        arch::halt();
    };

    // Tras ExitBootServices el núcleo es el único propietario de este rango
    // de RAM convencional. Inicializarlo antes de crear la referencia Rust.
    let frames = unsafe {
        let ptr = base as *mut Frame;
        ptr.write_bytes(0, CAPACITY);
        core::slice::from_raw_parts_mut(ptr, CAPACITY)
    };
    let mut shell = Shell::new(Pool::new(frames), Some(pages));
    arch::log(format_args!(
        "gaussOs-lab: kernel activo, RAMFS en {base:#x}\n"
    ));
    if console(&mut shell, &mut port).is_err() {
        arch::log(format_args!("Error de escritura en COM1\n"));
    }
    arch::halt()
}

#[cfg(target_os = "uefi")]
fn console(shell: &mut Shell<'_>, port: &mut arch::Serial) -> core::fmt::Result {
    use core::fmt::Write;
    use input::{Event, Input};
    let mut input = Input::new();
    writeln!(
        port,
        "\ngaussOs-lab {} | x86_64 | help para empezar",
        env!("CARGO_PKG_VERSION")
    )?;
    write!(port, "gauss> ")?;
    loop {
        match input.push(port.read()) {
            Event::Echo(c) => port.write_char(c as char)?,
            Event::Backspace => port.write_str("\x08 \x08")?,
            Event::Cancel => port.write_str("^U\ngauss> ")?,
            Event::Overflow => port.write_str("\nLinea no valida o demasiado larga\ngauss> ")?,
            Event::Ignore => (),
            Event::Submit(line) => {
                writeln!(port)?;
                if shell.execute(line, port)? {
                    return Ok(());
                }
                write!(port, "gauss> ")?;
            }
        }
    }
}
