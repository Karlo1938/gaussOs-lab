#![cfg_attr(target_os = "uefi", no_std)]
#![cfg_attr(target_os = "uefi", no_main)]

#[cfg(target_os = "uefi")]
mod arch;
#[cfg(any(test, target_os = "uefi"))]
mod boot;
mod kernel;

#[cfg(not(target_os = "uefi"))]
fn main() -> std::io::Result<()> {
    use kernel::{Shell, memory::Pool};
    use std::io::{self, IsTerminal, Write};

    let mut ram = vec![[0u8; kernel::memory::PAGE]; kernel::memory::CAPACITY];
    let pool = Pool::new(&mut ram);
    let mut shell = Shell::new(pool, None);
    let mut out = io::stdout().lock();
    writeln!(out, "gaussOs-lab | simulador local | help para empezar")?;
    let interactive = io::stdin().is_terminal();
    let mut lines = io::stdin().lines();
    loop {
        if interactive {
            write!(out, "gauss> ")?;
            out.flush()?;
        }
        let Some(line) = lines.next() else {
            break;
        };
        let line = line?;
        if line.len() > kernel::LINE_LIMIT || !line.bytes().all(|c| matches!(c, 32..=126)) {
            writeln!(out, "Entrada no valida")?;
            continue;
        }
        let mut reply = String::new();
        let stop = shell.execute(&line, &mut reply).unwrap();
        write!(out, "{reply}")?;
        out.flush()?;
        if stop {
            break;
        }
    }
    Ok(())
}

#[cfg(target_os = "uefi")]
#[unsafe(no_mangle)]
unsafe extern "efiapi" fn efi_main(image: boot::Handle, table: *mut boot::SystemTable) -> usize {
    // UEFI entrega el identificador de esta imagen y la tabla del sistema al entrar.
    match unsafe { boot::start(image, table) } {
        Ok(memory) => {
            arch::disable_interrupts();
            kernel::run(memory)
        }
        Err(status) => {
            // Tras intentar ExitBootServices el firmware puede estar a medio cerrar.
            arch::log(format_args!("gaussOs: error UEFI {status:#x}\n"));
            arch::halt()
        }
    }
}

#[cfg(target_os = "uefi")]
#[panic_handler]
fn panic(info: &core::panic::PanicInfo) -> ! {
    arch::log(format_args!("gaussOs: panic: {info}\n"));
    arch::halt()
}
