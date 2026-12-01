use bitfield::{bitfield_bitrange, bitfield_fields};
use const_default::ConstDefault;
use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout};

#[cfg(feature = "rkyv")]
use {
    bytecheck::CheckBytes,
    rkyv::{Archive, Portable, Serialize},
};

#[repr(C, packed)]
#[allow(non_camel_case_types)]
#[derive(Debug, Clone, Copy, Default, ConstDefault, PartialEq)] //
#[derive(IntoBytes, FromBytes, Immutable, KnownLayout)] //
#[cfg_attr(feature = "rkyv", derive(CheckBytes))]
/// TI112, `P_ME_NC_1`, Parameter of measured values, short floating point number
///
/// Its kind ([`QPM`]) is set by [`Self::new`] and read by [`Self::qpm`]; only
/// the value can be changed.
pub struct P_ME_NC_1 {
    pub value: f32,
    pub(crate) qpm: QPM,
}

#[repr(C, packed)]
#[allow(non_camel_case_types)]
#[derive(Debug, Clone, Copy, Default, ConstDefault, PartialEq)] //
#[derive(IntoBytes, FromBytes, Immutable, KnownLayout)] //
#[cfg_attr(feature = "rkyv", derive(CheckBytes))]
/// TI111, `P_ME_NB_1`, Parameter of measured values, scaled value
///
/// Its kind ([`QPM`]) is set by [`Self::new`] and read by [`Self::qpm`]; only
/// the value can be changed.
pub struct P_ME_NB_1 {
    pub value: i16,
    pub(crate) qpm: QPM,
}

impl P_ME_NC_1 {
    /// A parameter of kind `kpa`, with LPC and POP 0 (IEC 60870-5-101
    /// 7.2.6.24: not used)
    #[must_use]
    pub const fn new(value: f32, kpa: Kpa) -> Self {
        Self {
            value,
            qpm: QPM(kpa.0),
        }
    }

    /// The qualifier of parameter of measured values
    #[must_use]
    pub const fn qpm(&self) -> QPM {
        self.qpm
    }
}

impl P_ME_NB_1 {
    /// A parameter of kind `kpa`, with LPC and POP 0 (IEC 60870-5-101
    /// 7.2.6.24: not used)
    #[must_use]
    pub const fn new(value: i16, kpa: Kpa) -> Self {
        Self {
            value,
            qpm: QPM(kpa.0),
        }
    }

    /// The qualifier of parameter of measured values
    #[must_use]
    pub const fn qpm(&self) -> QPM {
        self.qpm
    }
}

#[repr(transparent)]
#[derive(Debug, Clone, Copy, Default, ConstDefault, PartialEq)] //
#[derive(IntoBytes, FromBytes, Immutable, KnownLayout)] //
#[cfg_attr(feature = "rkyv", derive(Archive, Serialize, Portable, CheckBytes))] //
#[cfg_attr(feature = "rkyv", rkyv(as = Self))]
pub struct QPM(pub u8);

/// KPA, the kind of parameter of a [`QPM`]: 0..=63 (IEC 60870-5-101
/// 7.2.6.24). 0 is not used, 1..=4 are the standard kinds, 5..=31 are
/// reserved for the standard, 32..=63 are private.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Kpa(u8);

impl Kpa {
    /// Not used
    pub const UNUSED: Self = Self(0);
    /// Threshold value
    pub const THRESHOLD_VALUE: Self = Self(1);
    /// Smoothing factor (filter time constant)
    pub const SMOOTHING_FACTOR: Self = Self(2);
    /// Low limit for transmission of measured values
    pub const LOW_LIMIT_FOR_TX: Self = Self(3);
    /// High limit for transmission of measured values
    pub const HIGH_LIMIT_FOR_TX: Self = Self(4);

    /// The kind `kpa`; `None` above 63, which doesn't fit the 6 bits of KPA.
    #[must_use]
    pub const fn new(kpa: u8) -> Option<Self> {
        if kpa <= 63 {
            Some(Self(kpa))
        } else {
            None
        }
    }

    #[must_use]
    pub const fn get(self) -> u8 {
        self.0
    }
}

#[cfg(feature = "rkyv")]
crate::unsafe_resolve_as!(P_ME_NC_1, r1, struct, rkyv::rend::f32_le, value, QPM, qpm);
#[cfg(feature = "rkyv")]
crate::unsafe_resolve_as!(P_ME_NB_1, r2, struct, rkyv::rend::i16_le, value, QPM, qpm);

// this is a cbindgen-friendly way of generating bitfield accessors
// cbindgen can't eat bitfield! macro directly
bitfield_bitrange! { struct QPM(u8) }

impl QPM {
    bitfield_fields! {
        u8;
        pub pop, set_pop: 7;
        pub lpc, set_lpc: 6;
        pub kpa, set_kpa: 5,0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kpa_takes_six_bits() {
        assert_eq!(Kpa::new(0), Some(Kpa::UNUSED));
        assert_eq!(Kpa::new(63).map(Kpa::get), Some(63));
        assert_eq!(Kpa::new(64), None);
        assert_eq!(Kpa::new(u8::MAX), None);
    }

    #[test]
    fn new_sets_the_kind_with_lpc_and_pop_clear() {
        let kpa = Kpa::new(49).unwrap();
        let p = P_ME_NC_1::new(2.5, kpa);
        assert_eq!({ p.value }, 2.5);
        assert_eq!(p.qpm(), QPM(49));
        assert_eq!(p.qpm().kpa(), 49);
        assert!(!p.qpm().lpc() && !p.qpm().pop());

        let kpa = Kpa::new(63).unwrap();
        let p = P_ME_NB_1::new(-7, kpa);
        assert_eq!({ p.value }, -7);
        assert_eq!(p.qpm(), QPM(63));
    }

    #[test]
    fn the_wire_layout_is_unchanged() {
        assert_eq!(size_of::<P_ME_NB_1>(), 3);
        assert_eq!(size_of::<P_ME_NC_1>(), 5);
        assert_eq!(
            P_ME_NC_1::new(1.0, Kpa::new(50).unwrap()).as_bytes(),
            [0x00, 0x00, 0x80, 0x3f, 50]
        );
        assert_eq!(
            P_ME_NB_1::new(0x0102, Kpa::THRESHOLD_VALUE).as_bytes(),
            [0x02, 0x01, 1]
        );
    }

    #[test]
    fn the_default_is_kind_0() {
        assert_eq!(P_ME_NC_1::default().qpm(), QPM(0));
        assert_eq!(P_ME_NB_1::default().qpm().kpa(), Kpa::UNUSED.get());
    }
}
