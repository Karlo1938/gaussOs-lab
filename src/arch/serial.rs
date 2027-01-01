//! UART 16550 de COM1 en QEMU, por sondeo y sin interrupciones.

use core::{arch::asm, fmt, hint::spin_loop};

const COM1: u16 = 0x3f8;
const LSR: u16 = 5;

fn input(reg: u16) -> u8 {
    let value;
    // Solo se accede a los registros de COM1 desde el núcleo x64.
    unsafe {
        asm!("in al, dx", in("dx") COM1 + reg, out("al") value, options(nostack, nomem, preserves_flags))
    }
    value
}

fn output(reg: u16, value: u8) {
    unsafe {
        asm!("out dx, al", in("dx") COM1 + reg, in("al") value, options(nostack, nomem, preserves_flags))
    }
}

pub struct Serial;

impl Serial {
    pub fn open() -> Option<Self> {
        if input(LSR) == 0xff {
            return None;
        }
        output(3, 0x03);
        output(1, 0); // desactivar interrupciones
        output(3, 0x80); // divisor 1, 115200 baudios
        output(0, 1);
        output(1, 0);
        output(3, 0x03); // 8N1
        output(2, 0x07); // FIFO
        output(4, 0x03); // DTR y RTS
        Some(Self)
    }

    pub fn read(&mut self) -> u8 {
        loop {
            if input(LSR) & 1 != 0 {
                return input(0);
            }
            spin_loop();
        }
    }

    fn send(&mut self, byte: u8) -> fmt::Result {
        for _ in 0..100_000 {
            if input(LSR) & 0x20 != 0 {
                output(0, byte);
                return Ok(());
            }
            spin_loop();
        }
        Err(fmt::Error)
    }
}

impl fmt::Write for Serial {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        for byte in text.bytes() {
            if byte == b'\n' {
                self.send(b'\r')?;
            }
            self.send(byte)?;
        }
        Ok(())
    }
}
