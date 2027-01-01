use super::{
    memory::{PAGE, Pool},
    ramfs::RamFs,
};
use core::fmt::{self, Write};

const HELP: &str = "\
help              Lista de comandos
version           Version del sistema
cpu               Fabricante y modelo de CPU
mem               Memoria y paginas libres
ls                Archivos y tamanos en bytes
write N TEXTO     Crear o sustituir un archivo
append N TEXTO    Agregar texto sin separador
cat N             Mostrar contenido
mv N NUEVO        Cambiar nombre
rm N              Borrar de RAM
echo TEXTO        Mostrar texto
clear             Limpiar terminal
halt              Detener y perder la sesion en RAM";

pub struct Shell<'a> {
    fs: RamFs<'a>,
    conventional: Option<u64>,
    capacity: u32,
}

fn split(input: &str) -> (&str, &str) {
    input
        .trim_start()
        .split_once(' ')
        .unwrap_or((input.trim_start(), ""))
}

impl<'a> Shell<'a> {
    pub fn new(pool: Pool<'a>, conventional: Option<u64>) -> Self {
        let capacity = pool.available();
        Self {
            fs: RamFs::new(pool),
            conventional,
            capacity,
        }
    }

    /// Devuelve true solo si se ha solicitado una parada explícita.
    pub fn execute(&mut self, line: &str, out: &mut impl Write) -> Result<bool, fmt::Error> {
        let (cmd, args) = split(line);
        let (name, rest) = split(args);
        let extra = !rest.trim().is_empty();
        let result = match cmd {
            "" => return Ok(false),
            "help" => writeln!(out, "{HELP}"),
            "version" => writeln!(out, "gaussOs-lab {}", env!("CARGO_PKG_VERSION")),
            "cpu" => cpu(out),
            "mem" => {
                match self.conventional {
                    Some(n) => writeln!(out, "RAM convencional al arrancar: {n} paginas")?,
                    None => writeln!(out, "RAM simulada")?,
                }
                writeln!(
                    out,
                    "RAMFS: {}/{} paginas libres de {PAGE} bytes",
                    self.fs.free_pages(),
                    self.capacity
                )
            }
            "ls" => {
                let mut count = 0;
                for (file, size) in self.fs.list() {
                    writeln!(out, "{size:4}  {file}")?;
                    count += 1;
                }
                writeln!(out, "{count} archivo(s)")
            }
            "write" | "append" => report(out, self.fs.write(name, rest, cmd == "append")),
            "cat" if !extra => match self.fs.read(name) {
                Ok(text) => writeln!(out, "{text}"),
                Err(e) => writeln!(out, "Error: {e}"),
            },
            "rm" if !extra => report(out, self.fs.remove(name)),
            "mv" => report(out, self.fs.rename(name, rest.trim())),
            "echo" => writeln!(out, "{args}"),
            "clear" => out.write_str("\x1b[2J\x1b[H"),
            "halt" if args.trim().is_empty() => {
                writeln!(out, "Sistema detenido")?;
                return Ok(true);
            }
            _ => writeln!(out, "Comando o argumentos no validos. Usa help."),
        };
        result.map(|_| false)
    }
}

fn report(out: &mut impl Write, result: Result<(), &str>) -> fmt::Result {
    match result {
        Ok(()) => writeln!(out, "OK"),
        Err(e) => writeln!(out, "Error: {e}"),
    }
}

fn cpu(out: &mut impl Write) -> fmt::Result {
    use core::arch::x86_64::__cpuid;
    let id = __cpuid(0);
    let mut vendor = [0; 12];
    for (dst, word) in vendor
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip([id.ebx, id.edx, id.ecx])
    {
        dst.copy_from_slice(&word.to_le_bytes());
    }
    writeln!(
        out,
        "x86_64 | {}",
        core::str::from_utf8(&vendor).unwrap_or("?")
    )?;
    if __cpuid(0x80000000).eax >= 0x80000004 {
        let mut brand = [0; 48];
        for (block, leaf) in brand
            .as_chunks_mut::<16>()
            .0
            .iter_mut()
            .zip(0x80000002..=0x80000004)
        {
            let r = __cpuid(leaf);
            for (dst, word) in block
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip([r.eax, r.ebx, r.ecx, r.edx])
            {
                dst.copy_from_slice(&word.to_le_bytes());
            }
        }
        let model = core::str::from_utf8(&brand)
            .unwrap_or("?")
            .trim_matches('\0')
            .trim();
        writeln!(out, "{model}")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn file_lifecycle_and_shutdown() {
        let mut frames = [[0; PAGE]; 2];
        let mut shell = Shell::new(Pool::new(&mut frames), Some(4096));
        for (line, expected) in [
            ("write nota Hola", "OK"),
            ("append nota  mundo", "OK"),
            ("mv nota saludo", "OK"),
            ("ls", "10  saludo"),
            ("cat saludo", "Hola mundo"),
            ("mem", "1/2"),
            ("rm saludo otra", "no validos"),
            ("rm saludo", "OK"),
            ("cat saludo", "inexistente"),
            ("mem", "2/2"),
            ("cpu", "x86_64"),
            ("halt ahora", "no validos"),
        ] {
            let mut out = String::new();
            assert!(!shell.execute(line, &mut out).unwrap());
            assert!(out.contains(expected), "{line} => {out}");
        }
        assert!(shell.execute("halt", &mut String::new()).unwrap());
    }
}
