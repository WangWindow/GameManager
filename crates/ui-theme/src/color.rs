//! A dependency-free sRGB color value stored as `0xRRGGBBAA`.

/// An opaque or translucent sRGB color.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Color(u32);

impl Color {
    /// Build an opaque color from `0xRRGGBB`.
    #[must_use]
    pub const fn rgb(rgb: u32) -> Self {
        Self((rgb << 8) | 0xFF)
    }

    /// Build a color from components.
    #[must_use]
    pub const fn rgba(red: u8, green: u8, blue: u8, alpha: u8) -> Self {
        Self(((red as u32) << 24) | ((green as u32) << 16) | ((blue as u32) << 8) | alpha as u32)
    }

    /// The packed `0xRRGGBBAA` value.
    #[must_use]
    pub const fn value(self) -> u32 {
        self.0
    }

    /// The channel values in RGBA order.
    #[must_use]
    pub const fn channels(self) -> (u8, u8, u8, u8) {
        let [red, green, blue, alpha] = self.0.to_be_bytes();
        (red, green, blue, alpha)
    }

    /// Replace only the alpha channel.
    #[must_use]
    pub const fn with_alpha(self, alpha: u8) -> Self {
        Self((self.0 & 0xFFFF_FF00) | alpha as u32)
    }

    /// Alpha as a unit value.
    #[must_use]
    pub fn alpha(self) -> f32 {
        f32::from(self.channels().3) / 255.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgb_and_rgba_pack_unambiguously() {
        assert_eq!(Color::rgb(0x112233).value(), 0x112233FF);
        assert_eq!(Color::rgba(0x11, 0x22, 0x33, 0x44).value(), 0x11223344);
        assert_eq!(Color::rgb(0x112233).channels(), (0x11, 0x22, 0x33, 0xFF));
        assert_eq!(Color::rgba(1, 2, 3, 4).with_alpha(9).value(), 0x01020309);
    }
}
