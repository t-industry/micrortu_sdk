use bitfield::{bitfield_bitrange, bitfield_fields};
use const_default::ConstDefault;
use int_enum::IntEnum;
use zerocopy::{FromBytes, Immutable, IntoBytes, KnownLayout};

#[cfg(feature = "rkyv")]
use {
    bytecheck::CheckBytes,
    rkyv::{Archive, Portable, Serialize},
};

/// TI100, `C_IC_NA_1`, Interrogation command
#[allow(non_camel_case_types)]
#[derive(Debug, Clone, Copy, Default, ConstDefault, PartialEq, Eq)] //
#[derive(IntoBytes, FromBytes, Immutable, KnownLayout)]
#[cfg_attr(feature = "rkyv", derive(Archive, Serialize, Portable, CheckBytes))] //
#[cfg_attr(feature = "rkyv", rkyv(as = Self))]
#[repr(transparent)]
pub struct C_IC_NA_1 {
    pub qoi: u8,
}

/// TI101, `C_CI_NA_1`, Counter interrogation command
#[allow(non_camel_case_types)]
#[derive(Debug, Clone, Copy, Default, ConstDefault, PartialEq, Eq)] //
#[derive(IntoBytes, FromBytes, Immutable, KnownLayout)]
#[cfg_attr(feature = "rkyv", derive(Archive, Serialize, Portable, CheckBytes))] //
#[cfg_attr(feature = "rkyv", rkyv(as = Self))]
#[repr(transparent)]
pub struct C_CI_NA_1 {
    pub qcc: QCC,
}

/// Qualifier of counter interrogation command (IEC 60870-5-101 7.2.6.23)
///
/// - bits 0..=5: `RQT` request, see [`RQT`]
/// - bits 6..=7: `FRZ` freeze, see [`FRZ`]
#[derive(Debug, Clone, Copy, Default, ConstDefault, PartialEq, Eq)] //
#[derive(IntoBytes, FromBytes, Immutable, KnownLayout)]
#[cfg_attr(feature = "rkyv", derive(Archive, Serialize, Portable, CheckBytes))] //
#[cfg_attr(feature = "rkyv", rkyv(as = Self))]
#[repr(transparent)]
pub struct QCC(pub u8);

// this is a cbindgen-friendly way of generating bitfield accessors
// cbindgen can't eat bitfield! macro directly
bitfield_bitrange! { struct QCC(u8) }

impl QCC {
    bitfield_fields! {
        u8;
        pub rqt, set_rqt: 5, 0;
        pub frz, set_frz: 7, 6;
    }
}

/// `RQT` part of the qualifier of counter interrogation
#[repr(u8)]
#[derive(Debug, Clone, Copy, Eq, PartialEq, IntEnum)]
pub enum RQT {
    // 0 = no counter requested (not used)
    Group1 = 1,
    Group2 = 2,
    Group3 = 3,
    Group4 = 4,
    General = 5,
    // 6..31  = reserved for standard
    // 32..63 = reserved for custom use
}

/// `FRZ` part of the qualifier of counter interrogation
#[repr(u8)]
#[derive(Debug, Clone, Copy, Eq, PartialEq, IntEnum)]
pub enum FRZ {
    /// Read, no freeze or reset
    Read = 0,
    /// Counter freeze without reset
    Freeze = 1,
    /// Counter freeze with reset
    FreezeAndReset = 2,
    /// Counter reset
    Reset = 3,
}

/// TI102, `C_RD_NA_1`, Read command
#[allow(non_camel_case_types)]
#[derive(Debug, Clone, Copy, Default, ConstDefault, PartialEq, Eq)] //
#[derive(IntoBytes, FromBytes, Immutable, KnownLayout)]
#[cfg_attr(feature = "rkyv", derive(Archive, Serialize, Portable, CheckBytes))] //
#[cfg_attr(feature = "rkyv", rkyv(as = Self))]
#[repr(transparent)]
pub struct C_RD_NA_1 {}

/// TI104, `C_TS_NA_1`, Test command
#[allow(non_camel_case_types)]
#[derive(Debug, Clone, Copy, Default, ConstDefault, PartialEq, Eq)] //
#[derive(IntoBytes, FromBytes, Immutable, KnownLayout)]
#[cfg_attr(feature = "rkyv", derive(Archive, Serialize, Portable, CheckBytes))] //
#[cfg_attr(feature = "rkyv", rkyv(as = Self))]
#[repr(C)]
pub struct C_TS_NA_1 {
    /// 0b10101010
    pub pat0: u8,
    /// 0b01010101
    pub pat1: u8,
}

/// Qualifier Of Interrogation
#[repr(u8)]
#[derive(Debug, Clone, Copy, Eq, PartialEq, IntEnum)]
pub enum QOI {
    // 0 = not used
    // 1..19 = reserved for standard
    StationInterrogation = 20,
    Group1 = 21,
    Group2 = 22,
    Group3 = 23,
    Group4 = 24,
    Group5 = 25,
    Group6 = 26,
    Group7 = 27,
    Group8 = 28,
    Group9 = 29,
    Group10 = 30,
    Group11 = 31,
    Group12 = 32,
    Group13 = 33,
    Group14 = 34,
    Group15 = 35,
    Group16 = 36,
    // 37..63  = reserved for standard
    // 64..255 = reserved for custom use
}
