//! Écriture bit à bit, poids fort d'abord.

#[derive(Default)]
pub struct Bits {
    pub bytes: Vec<u8>,
    hold: u64,
    count: u32,
}

impl Bits {
    /// Ajoute les `bits` bits de poids faible de `value`, 32 au plus.
    pub fn put(&mut self, value: u32, bits: u32) {
        let mask = (1u64 << bits) - 1;
        self.hold = self.hold << bits | u64::from(value) & mask;
        self.count += bits;
        while self.count >= 8 {
            self.count -= 8;
            self.bytes.push((self.hold >> self.count) as u8);
        }
    }

    /// `n` zéros puis un.
    pub fn unary(&mut self, mut n: u32) {
        while n >= 31 {
            self.put(0, 31);
            n -= 31;
        }
        self.put(1, n + 1);
    }

    pub fn align(&mut self) {
        if self.count > 0 {
            self.put(0, 8 - self.count);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bits_are_packed_from_the_top() {
        let mut b = Bits::default();
        b.put(0b101, 3);
        b.put(0xffff_ffff, 32);
        b.put(0, 2);
        b.align();
        assert_eq!(b.bytes, [0b1011_1111, 0xff, 0xff, 0xff, 0b1110_0000]);
        let mut b = Bits::default();
        b.unary(33);
        b.unary(0);
        b.align();
        assert_eq!(b.bytes, [0, 0, 0, 0, 0b0110_0000]);
    }
}
