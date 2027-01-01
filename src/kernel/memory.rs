pub const PAGE: usize = 4096;
pub const CAPACITY: usize = 32;
pub type Frame = [u8; PAGE];

/// El índice solo puede obtenerse al reservar una página. Se consume al liberarla.
pub struct Page(usize);

pub struct Pool<'a> {
    frames: &'a mut [Frame],
    free: u32,
}

impl<'a> Pool<'a> {
    pub fn new(frames: &'a mut [Frame]) -> Self {
        assert!(frames.len() <= CAPACITY);
        let free = ((1u64 << frames.len()) - 1) as u32;
        Self { frames, free }
    }

    pub fn available(&self) -> u32 {
        self.free.count_ones()
    }

    pub fn allocate(&mut self) -> Option<Page> {
        if self.free == 0 {
            return None;
        }
        let index = self.free.trailing_zeros() as usize;
        self.free &= !(1 << index);
        self.frames[index].fill(0);
        Some(Page(index))
    }

    pub fn release(&mut self, page: Page) {
        self.free |= 1 << page.0;
    }

    pub fn data(&self, page: &Page) -> &Frame {
        &self.frames[page.0]
    }

    pub fn data_mut(&mut self, page: &Page) -> &mut Frame {
        &mut self.frames[page.0]
    }
}

#[test]
fn pages_do_not_alias_and_recycled_data_is_cleared() {
    let mut ram = [[0; PAGE]; 2];
    let mut pool = Pool::new(&mut ram);
    let first = pool.allocate().unwrap();
    let second = pool.allocate().unwrap();
    assert!(pool.allocate().is_none());
    pool.data_mut(&first)[0] = 9;
    pool.data_mut(&second)[0] = 7;
    assert_eq!(pool.data(&first)[0], 9);
    pool.release(first);
    let reused = pool.allocate().unwrap();
    assert_eq!(pool.data(&reused)[0], 0);
    assert_eq!(pool.data(&second)[0], 7);
}
