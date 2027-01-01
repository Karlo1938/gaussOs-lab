//! Interfaz mínima con UEFI x64. Solo se describen los prefijos utilizados.

use core::{ffi::c_void, mem::MaybeUninit};

pub type Handle = *mut c_void;
type Status = usize;
const INVALID_PARAMETER: Status = (1 << 63) | 2;

#[repr(C)]
pub struct SystemTable {
    header: [u64; 3],
    vendor: *const u16,
    revision: u32,
    input_handle: Handle,
    input: *mut c_void,
    output_handle: Handle,
    output: *mut TextOutput,
    error_handle: Handle,
    error: *mut TextOutput,
    runtime: *mut c_void,
    boot: *const BootServices,
}

#[repr(C)]
struct TextOutput {
    reset: usize,
    write: unsafe extern "efiapi" fn(*mut TextOutput, *const u16) -> Status,
}

#[repr(C)]
struct BootServices {
    header: [u64; 3],
    // RaiseTPL, RestoreTPL, AllocatePages, FreePages.
    before_map: [usize; 4],
    get_map:
        unsafe extern "efiapi" fn(*mut usize, *mut u8, *mut usize, *mut usize, *mut u32) -> Status,
    // Desde AllocatePool hasta UnloadImage, ambos incluidos.
    before_exit: [usize; 21],
    exit: unsafe extern "efiapi" fn(Handle, usize) -> Status,
}

const _: () = {
    assert!(core::mem::offset_of!(SystemTable, output) == 64);
    assert!(core::mem::offset_of!(SystemTable, boot) == 96);
    assert!(core::mem::offset_of!(BootServices, get_map) == 56);
    assert!(core::mem::offset_of!(BootServices, exit) == 232);
};

#[repr(C)]
struct Descriptor {
    kind: u32,
    physical: u64,
    virtual_address: u64,
    pages: u64,
    attributes: u64,
}

// El firmware puede dejar bytes de relleno sin inicializar.
#[repr(align(8))]
struct Buffer([MaybeUninit<u8>; 64 * 1024]);
static mut MAP: Buffer = Buffer([MaybeUninit::uninit(); 64 * 1024]);

pub struct MemoryMap<'a> {
    bytes: &'a [MaybeUninit<u8>],
    stride: usize,
}

impl MemoryMap<'_> {
    fn descriptors(&self) -> impl Iterator<Item = Descriptor> + '_ {
        self.bytes.chunks_exact(self.stride).map(|entry| {
            // get_map inicializa los campos de cada descriptor. El tamaño puede
            // incluir extensiones del firmware, por eso avanzamos por stride.
            unsafe { entry.as_ptr().cast::<Descriptor>().read_unaligned() }
        })
    }

    pub fn conventional_pages(&self) -> u64 {
        self.descriptors()
            .filter(|d| d.kind == 7)
            .map(|d| d.pages)
            .sum()
    }

    // Solo RAM convencional, sin atributos de runtime, solo lectura o protección.
    // El núcleo conserva las tablas x64 de UEFI con el mapeo identidad.
    pub fn pool_base(&self, pages: usize) -> Option<usize> {
        const EXCLUDED: u64 = (1 << 63) | 0x20000 | 0x2000 | 0x1000;
        const PAGE: usize = crate::kernel::memory::PAGE;
        self.descriptors().find_map(|d| {
            if d.kind != 7 || d.attributes & EXCLUDED != 0 || pages == 0 {
                return None;
            }
            let start = usize::try_from(d.physical).ok()?;
            let end = start.checked_add(usize::try_from(d.pages).ok()?.checked_mul(PAGE)?)?;
            let base = start.max(0x100000);
            (base.is_multiple_of(PAGE) && base.checked_add(pages.checked_mul(PAGE)?)? <= end)
                .then_some(base)
        })
    }
}

/// El llamador debe entrar una sola vez con los parámetros originales de UEFI.
pub unsafe fn start(image: Handle, table: *mut SystemTable) -> Result<MemoryMap<'static>, Status> {
    let output = unsafe { (*table).output };
    if !output.is_null() {
        let mut message = [0u16; 64];
        for (unit, ch) in message
            .iter_mut()
            .zip("gaussOs | Iniciando el kernel...\r\n".encode_utf16())
        {
            *unit = ch;
        }
        unsafe { ((*output).write)(output, message.as_ptr()) };
    }

    // La imagen conserva este búfer después de abandonar los servicios UEFI.
    let storage = &raw mut MAP;
    let buffer = unsafe { &mut *storage };
    let services = unsafe { (*table).boot };
    let get_map = unsafe { (*services).get_map };
    let exit = unsafe { (*services).exit };
    for _ in 0..2 {
        let mut size = buffer.0.len();
        let (mut key, mut stride, mut version) = (0, 0, 0);
        let status = unsafe {
            get_map(
                &mut size,
                buffer.0.as_mut_ptr().cast(),
                &mut key,
                &mut stride,
                &mut version,
            )
        };
        if status != 0 {
            return Err(status);
        }
        if stride < size_of::<Descriptor>()
            || size == 0
            || size > buffer.0.len()
            || !size.is_multiple_of(stride)
        {
            return Err(INVALID_PARAMETER);
        }
        // No llamar a otros servicios entre GetMemoryMap y ExitBootServices.
        match unsafe { exit(image, key) } {
            0 => {
                return Ok(MemoryMap {
                    bytes: &buffer.0[..size],
                    stride,
                });
            }
            INVALID_PARAMETER => continue, // El firmware cambió la clave del mapa.
            error => return Err(error),
        }
    }
    Err(INVALID_PARAMETER)
}

#[cfg(test)]
mod tests;
