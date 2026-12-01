//! Status words and measurements reported by the controller.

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

/// Active alarms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Alarms {
    /// Pressure sensor disconnected.
    pub pressure_sensor_open: bool,
    /// Pressure sensor short circuit.
    pub pressure_sensor_short: bool,
    /// Temperature sensor disconnected.
    pub temperature_sensor_open: bool,
    /// Temperature sensor short circuit.
    pub temperature_sensor_short: bool,
    /// MOP, high pressure alarm.
    pub high_pressure: bool,
    /// LOP, low pressure alarm.
    pub low_pressure: bool,
    /// HSH, high superheat alarm.
    pub high_superheat: bool,
    /// LSH, low superheat alarm.
    pub low_superheat: bool,
    /// FrE, freezing protection alarm.
    pub freezing: bool,
}

impl Alarms {
    /// Alarm bits defined by the manual.
    const MASK: u16 = 0b0000_0111_1100_1111;

    /// Decode the alarm status register (40110), or `None` if no alarm is active.
    pub const fn from_bits(bits: u16) -> Option<Self> {
        if bits & Self::MASK == 0 {
            return None;
        }

        Some(Self {
            pressure_sensor_open: bit(bits, 0),
            pressure_sensor_short: bit(bits, 1),
            temperature_sensor_open: bit(bits, 2),
            temperature_sensor_short: bit(bits, 3),
            high_pressure: bit(bits, 6),
            low_pressure: bit(bits, 7),
            high_superheat: bit(bits, 8),
            low_superheat: bit(bits, 9),
            freezing: bit(bits, 10),
        })
    }

    /// Encode as the alarm status register's bits.
    pub const fn bits(&self) -> u16 {
        self.pressure_sensor_open as u16
            | (self.pressure_sensor_short as u16) << 1
            | (self.temperature_sensor_open as u16) << 2
            | (self.temperature_sensor_short as u16) << 3
            | (self.high_pressure as u16) << 6
            | (self.low_pressure as u16) << 7
            | (self.high_superheat as u16) << 8
            | (self.low_superheat as u16) << 9
            | (self.freezing as u16) << 10
    }
}

/// Present measurements and alarms.
///
/// Measurements come in the units the controller is set to display, metric or
/// imperial.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "defmt", derive(defmt::Format))]
pub struct Measurements {
    /// Active alarms, or `None` if there are none.
    pub alarms: Option<Alarms>,
    /// Superheat, in 0.1 K (0.1 °F).
    pub superheat: i16,
    /// Saturation temperature, in 0.1 °C (0.1 °F).
    pub saturation_temperature: i16,
    /// Evaporator outlet pressure, in 0.1 bar (0.1 psi) gauge.
    pub pressure: i16,
    /// Evaporator outlet temperature, in 0.1 °C (0.1 °F).
    pub temperature: i16,
    /// EEV opening, in 0.1 %.
    pub opening: u16,
}

#[cfg(test)]
mod tests {
    use super::*;

    const NO_ALARMS: Alarms = Alarms {
        pressure_sensor_open: false,
        pressure_sensor_short: false,
        temperature_sensor_open: false,
        temperature_sensor_short: false,
        high_pressure: false,
        low_pressure: false,
        high_superheat: false,
        low_superheat: false,
        freezing: false,
    };

    #[test]
    fn decodes_each_alarm() {
        type Field = fn(&mut Alarms) -> &mut bool;
        let cases: [(u8, Field); 9] = [
            (0, |a| &mut a.pressure_sensor_open),
            (1, |a| &mut a.pressure_sensor_short),
            (2, |a| &mut a.temperature_sensor_open),
            (3, |a| &mut a.temperature_sensor_short),
            (6, |a| &mut a.high_pressure),
            (7, |a| &mut a.low_pressure),
            (8, |a| &mut a.high_superheat),
            (9, |a| &mut a.low_superheat),
            (10, |a| &mut a.freezing),
        ];
        for (n, field) in cases {
            let mut expected = NO_ALARMS;
            *field(&mut expected) = true;
            assert_eq!(Alarms::from_bits(1 << n), Some(expected), "bit {n}");
        }
    }

    #[test]
    fn encodes_alarm_bits() {
        let bits = Alarms::MASK;
        assert_eq!(Alarms::from_bits(bits).map(|a| a.bits()), Some(bits));
        for n in 0..16 {
            let bits = 1 << n;
            let expected = (bits & Alarms::MASK != 0).then_some(bits);
            assert_eq!(Alarms::from_bits(bits).map(|a| a.bits()), expected, "bit {n}");
        }
    }

    #[test]
    fn no_alarm_without_defined_bits() {
        assert_eq!(Alarms::from_bits(0), None);
        assert_eq!(Alarms::from_bits(0b1111_1000_0011_0000), None);
    }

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
