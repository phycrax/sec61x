//! Status words reported by the controller.

/// Whether bit `n` of `bits` is set.
const fn bit(bits: u16, n: u8) -> bool {
    bits & (1 << n) != 0
}

/// Operation status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Status {
    /// Auxiliary relay output is on.
    pub aux_relay: bool,
    /// The EEV is operating.
    pub eev_running: bool,
    /// DIP switches 1 to 5, `true` when on.
    pub dip_switches: [bool; 5],
    /// An alarm is active.
    pub alarm: bool,
}

impl Status {
    /// Decode the operation status register (40102).
    pub const fn from_bits(bits: u16) -> Self {
        Self {
            aux_relay: bit(bits, 0),
            eev_running: bit(bits, 2),
            dip_switches: [bit(bits, 8), bit(bits, 9), bit(bits, 10), bit(bits, 11), bit(bits, 12)],
            alarm: bit(bits, 15),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_status() {
        let status = Status::from_bits(0b1001_0100_0000_0101);
        assert_eq!(
            status,
            Status {
                aux_relay: true,
                eev_running: true,
                dip_switches: [false, false, true, false, true],
                alarm: true,
            }
        );
    }

    #[test]
    fn ignores_undefined_status_bits() {
        let status = Status::from_bits(0b0110_0000_1111_1010);
        assert_eq!(
            status,
            Status {
                aux_relay: false,
                eev_running: false,
                dip_switches: [false; 5],
                alarm: false,
            }
        );
    }
}
