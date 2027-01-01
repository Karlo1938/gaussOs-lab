use super::memory::{CAPACITY, PAGE, Page, Pool};

type Result<T> = core::result::Result<T, &'static str>;
const MISSING: &str = "Archivo inexistente";
const FULL: &str = "Sin espacio en RAM";

struct File {
    name: [u8; 24],
    page: Page,
    len: usize,
}

impl File {
    fn name(&self) -> &str {
        core::str::from_utf8(&self.name)
            .unwrap()
            .trim_end_matches('\0')
    }

    fn validate(name: &str) -> Result<[u8; 24]> {
        if matches!(name, "" | "." | "..")
            || name.len() > 24
            || !name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
        {
            return Err("Nombre no valido");
        }
        let mut bytes = [0; 24];
        bytes[..name.len()].copy_from_slice(name.as_bytes());
        Ok(bytes)
    }
}

pub struct RamFs<'a> {
    files: [Option<File>; CAPACITY],
    pool: Pool<'a>,
}

impl<'a> RamFs<'a> {
    pub fn new(pool: Pool<'a>) -> Self {
        Self {
            files: core::array::from_fn(|_| None),
            pool,
        }
    }

    pub fn free_pages(&self) -> u32 {
        self.pool.available()
    }

    pub fn list(&self) -> impl Iterator<Item = (&str, usize)> {
        self.files
            .iter()
            .flatten()
            .map(|file| (file.name(), file.len))
    }

    fn index(&self, name: &str) -> Option<usize> {
        self.files
            .iter()
            .position(|slot| slot.as_ref().is_some_and(|f| f.name() == name))
    }

    pub fn read(&self, name: &str) -> Result<&str> {
        let file = self.files[self.index(name).ok_or(MISSING)?]
            .as_ref()
            .unwrap();
        let data = &self.pool.data(&file.page)[..file.len];
        Ok(core::str::from_utf8(data).unwrap())
    }

    pub fn write(&mut self, name: &str, text: &str, append: bool) -> Result<()> {
        let bytes = File::validate(name)?;
        let index = self
            .index(name)
            .or_else(|| self.files.iter().position(Option::is_none))
            .ok_or(FULL)?;
        let slot = &mut self.files[index];
        let start = if append {
            slot.as_ref().map_or(0, |f| f.len)
        } else {
            0
        };
        if text.len() > PAGE - start {
            return Err("Archivo demasiado largo");
        }
        if slot.is_none() {
            *slot = Some(File {
                name: bytes,
                page: self.pool.allocate().ok_or(FULL)?,
                len: 0,
            });
        }
        let file = slot.as_mut().unwrap();
        file.len = start + text.len();
        self.pool.data_mut(&file.page)[start..file.len].copy_from_slice(text.as_bytes());
        Ok(())
    }

    pub fn remove(&mut self, name: &str) -> Result<()> {
        let index = self.index(name).ok_or(MISSING)?;
        let file = self.files[index].take().unwrap();
        self.pool.release(file.page);
        Ok(())
    }

    pub fn rename(&mut self, name: &str, dest: &str) -> Result<()> {
        let index = self.index(name).ok_or(MISSING)?;
        if self.index(dest).is_some() {
            return Err("El destino ya existe");
        }
        self.files[index].as_mut().unwrap().name = File::validate(dest)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn full_pool_still_allows_overwrite_and_reuse() {
        let mut ram = [[0; PAGE]; 1];
        let mut fs = RamFs::new(Pool::new(&mut ram));
        fs.write("a", "uno", false).unwrap();
        assert_eq!(fs.write("b", "dos", false), Err(FULL));
        fs.write("a", "x", false).unwrap();
        assert_eq!(fs.read("a"), Ok("x"));
        fs.remove("a").unwrap();
        assert!(fs.remove("a").is_err());
        fs.write("b", "dos", false).unwrap();
        assert_eq!(fs.read("b"), Ok("dos"));
    }

    #[test]
    fn failed_appends_and_renames_are_atomic() {
        let mut ram = [[0; PAGE]; 2];
        let mut fs = RamFs::new(Pool::new(&mut ram));
        let full = "a".repeat(PAGE);
        fs.write("a", &full, false).unwrap();
        assert!(fs.write("a", "z", true).is_err());
        assert!(fs.write("../x", "", false).is_err());
        assert_eq!(fs.free_pages(), 1);
        fs.write("b", "", false).unwrap();
        assert!(fs.rename("a", "b").is_err());
        assert_eq!(fs.read("a"), Ok(full.as_str()));
    }
}
