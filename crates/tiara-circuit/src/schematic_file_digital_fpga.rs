//! A scalar board assignment annotates a physical terminal. It never sets
//! a voltage, joins equal captions, or supplies an implicit logic driver.

/// Three zero-based selections written by the pin editor (`FUN_00e0c0f0`).
/// The same group index has different meanings on different boards.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FpgaPin {
    pub package: u32,
    pub group: u32,
    pub pin: u32,
}

impl FpgaPin {
    pub(super) fn read(version: u16, header: &[u8], data: &[u8]) -> Result<Self, &'static str> {
        if !matches!(version, 0x44..=0x46)
            || !matches!(header, [0..=3, 0..=1, 1, 0, 0, 0, ..])
            || data.len() != 12
        {
            return Err("unsupported FPGA pin layout");
        }
        let word =
            |at: usize| u32::from_le_bytes([data[at], data[at + 1], data[at + 2], data[at + 3]]);
        let assignment = Self {
            package: word(0),
            group: word(4),
            pin: word(8),
        };
        assignment.validate()?;
        Ok(assignment)
    }

    /// Keep the allow-list sparse. An index below the largest observed one
    /// can still denote a reserved pin. Never derive a direction from a name.
    ///
    /// # Errors
    /// An undocumented board, group or pin cannot be used for digital timing.
    pub const fn validate(self) -> Result<(), &'static str> {
        if matches!((self.package, self.group, self.pin),
            (0, 0, 0..=10) | (0 | 3, 1, 0..=2) | (0 | 3, 2, 0)
            | (0, 3 | 5 | 8, 0..=3) | (0, 6, 0..=7) | (0, 7 | 11, 0..=1)
            | (0, 9 | 10, 0..=15) | (2, 1 | 3, 0..=1)
            | (3, 0, 0) | (3, 3, 0..=3 | 12) | (3, 4, 0..=11)
            | (4, 0, 1) | (4, 2, 0..=6 | 8..=14 | 16..=22 | 24..=30)
            | (4, 3, 0..=1) | (4, 4, 0..=3) | (4, 5, 0..=2)
        ) {
            Ok(())
        } else {
            Err("unknown FPGA board pin assignment")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::FpgaPin;

    #[test]
    fn fpga_pin_indices_are_package_specific_and_require_scalar_headers() {
        let header = [3, 1, 1, 0, 0, 0];
        let data = [4, 0, 0, 0, 2, 0, 0, 0, 30, 0, 0, 0];
        let pin = FpgaPin {
            package: 4,
            group: 2,
            pin: 30,
        };
        assert_eq!(FpgaPin::read(0x46, &header, &data), Ok(pin));
        for revision in 0x44..=0x46 {
            let switch = [0, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0];
            assert_eq!(
                FpgaPin::read(revision, &header, &switch),
                Ok(FpgaPin {
                    package: 0,
                    group: 1,
                    pin: 1
                })
            );
        }
        for revision in [0x43, 0x47] {
            assert!(FpgaPin::read(revision, &header, &data).is_err());
        }
        assert!(FpgaPin::read(0x46, &[0, 0, 2, 0, 0, 0], &data).is_err());
        assert!(FpgaPin::read(0x46, &header, &data[..11]).is_err());
        for bad in [
            FpgaPin { package: 0, ..pin },
            FpgaPin { group: 3, ..pin },
            FpgaPin { pin: 7, ..pin },
            FpgaPin {
                pin: u32::MAX,
                ..pin
            },
        ] {
            assert!(bad.validate().is_err());
        }
    }
}
