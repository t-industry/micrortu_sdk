//! Value and quality helpers of the information elements that carry a
//! quality: TI1, TI3, TI11, TI13, TI15 and TI136..=TI139.
//!
//! Each of them has:
//!
//! - `INVALID`: no value, IV set;
//! - `valid()`: the value unless IV is set;
//! - `good()`: the value unless any quality flag is set (IV, NT, SB, BL, OV);
//! - `get_qds()` / `get_qds_mut()`: the quality, the same way for every type;
//! - `From<Option<V>>`: a good value, or `INVALID` for `None`.
//!
//! ```
//! use micrortu_ie_base::{TI1, TI13};
//!
//! let x = TI13::from(21.5);
//! assert_eq!(x.valid(), Some(21.5));
//!
//! let mut y = TI13::from(None);
//! assert_eq!(y, TI13::INVALID);
//! assert_eq!(y.valid(), None);
//!
//! y = Some(3.0).into();
//! y.get_qds_mut().set_nt(true); // not topical: still a value, but not good
//! assert_eq!(y.valid(), Some(3.0));
//! assert_eq!(y.good(), None);
//!
//! let run = TI1::from(Some(true));
//! assert_eq!(run.good(), Some(true));
//! ```
//!
//! On the device's display and web an IV or NT point is shown in the warning
//! colour. Publish `INVALID` when there is no value, not when a value is
//! merely inactive: a lamp that is off is `TI1::from(false)`, valid.

use crate::{
    QualityDescriptor, SequenceNotation, DIQ, DPI, M_DP_NA_1, M_IT_NA_1, M_ME_NB_1, M_ME_NE_1,
    M_SP_NA_1, QDS, SIQ, TI136, TI137, TI138, TI139,
};

macro_rules! impl_quality_value {
    (
        $(#[$doc:meta])*
        $ty:ident, $v:ty, $q:ident,
        invalid: $invalid:expr,
        value: |$s:ident| $value:expr,
        from: |$x:ident| $from:expr $(,)?
    ) => {
        impl $ty {
            /// No value: the default value with IV set.
            pub const INVALID: Self = $invalid;

            /// The value, unless IV (invalid) is set. NT, SB, BL and OV
            /// still give the value; see [`Self::good`].
            #[must_use]
            pub fn valid(&self) -> Option<$v> {
                let $s = *self;
                (!self.get_qds().iv()).then(|| $value)
            }

            /// The value, unless any quality flag is set: IV, NT, SB, BL or
            /// OV.
            #[must_use]
            pub fn good(&self) -> Option<$v> {
                let $s = *self;
                self.get_qds().is_good().then(|| $value)
            }

            /// The quality descriptor, as a [`QualityDescriptor`].
            #[must_use]
            pub fn get_qds(&self) -> &dyn QualityDescriptor {
                &self.$q
            }

            /// The quality descriptor, as a mutable [`QualityDescriptor`].
            #[must_use]
            pub fn get_qds_mut(&mut self) -> &mut dyn QualityDescriptor {
                &mut self.$q
            }
        }

        $(#[$doc])*
        impl From<Option<$v>> for $ty {
            fn from(value: Option<$v>) -> Self {
                match value {
                    Some($x) => $from,
                    None => Self::INVALID,
                }
            }
        }
    };
}

impl_quality_value! {
    /// A good single point, or [`M_SP_NA_1::INVALID`].
    M_SP_NA_1, bool, value,
    invalid: Self { value: SIQ::INVALID },
    value: |s| s.value.spi(),
    from: |x| Self::from(x),
}

impl_quality_value! {
    /// A good double point, or [`M_DP_NA_1::INVALID`].
    M_DP_NA_1, DPI, value,
    invalid: Self { value: DIQ::INVALID },
    value: |s| s.value.dpi(),
    from: |x| {
        let mut value = DIQ::default();
        value.set_dpi(x);
        Self { value }
    },
}

impl_quality_value! {
    /// A good scaled measured value, or [`M_ME_NB_1::INVALID`].
    M_ME_NB_1, i16, qds,
    invalid: Self { value: 0, qds: QDS::INVALID },
    value: |s| s.value,
    from: |x| Self { value: x, qds: QDS::default() },
}

impl_quality_value! {
    /// A good floating point measured value, or [`M_ME_NE_1::INVALID`].
    M_ME_NE_1, f32, qds,
    invalid: Self { value: 0.0, qds: QDS::INVALID },
    value: |s| s.value,
    from: |x| Self { value: x, qds: QDS::default() },
}

impl_quality_value! {
    /// A good counter reading with all flags clear, or
    /// [`M_IT_NA_1::INVALID`]. To keep a counter's flags (CA, CY, SQ), write
    /// only its `value`.
    M_IT_NA_1, i32, seq,
    invalid: Self { value: 0, seq: SequenceNotation::INVALID },
    value: |s| s.value,
    from: |x| Self { value: x, seq: SequenceNotation(0) },
}

impl_quality_value! {
    /// A good value, or [`TI136::INVALID`].
    TI136, u32, qds,
    invalid: Self { value: 0, qds: QDS::INVALID },
    value: |s| s.value,
    from: |x| Self { value: x, qds: QDS::default() },
}

impl_quality_value! {
    /// A good value, or [`TI137::INVALID`].
    TI137, i32, qds,
    invalid: Self { value: 0, qds: QDS::INVALID },
    value: |s| s.value,
    from: |x| Self { value: x, qds: QDS::default() },
}

impl_quality_value! {
    /// A good value, or [`TI138::INVALID`].
    TI138, u64, qds,
    invalid: Self { value: 0, qds: QDS::INVALID },
    value: |s| s.value,
    from: |x| Self { value: x, qds: QDS::default() },
}

impl_quality_value! {
    /// A good value, or [`TI139::INVALID`].
    TI139, i64, qds,
    invalid: Self { value: 0, qds: QDS::INVALID },
    value: |s| s.value,
    from: |x| Self { value: x, qds: QDS::default() },
}

#[cfg(test)]
mod tests {
    use crate::{DPI, TI1, TI11, TI13, TI136, TI15, TI3};

    #[test]
    fn invalid_has_iv_only() {
        assert!(TI1::INVALID.get_qds().iv(), "TI1 invalid");
        assert!(!TI1::INVALID.get_qds().nt(), "TI1 invalid, not NT");
        assert!(TI13::INVALID.get_qds().iv(), "TI13 invalid");
        assert!(TI15::INVALID.get_qds().iv(), "TI15 invalid");
        assert_eq!(TI136::INVALID.valid(), None, "TI136 invalid");
    }

    #[test]
    fn valid_and_good() {
        let mut x = TI11::from(Some(-5));
        assert_eq!(x.valid(), Some(-5), "fresh value valid");
        assert_eq!(x.good(), Some(-5), "fresh value good");
        x.get_qds_mut().set_sb(true);
        assert_eq!(x.valid(), Some(-5), "substituted still valid");
        assert_eq!(x.good(), None, "substituted not good");
        x.get_qds_mut().set_iv(true);
        assert_eq!(x.valid(), None, "invalid");
    }

    #[test]
    fn points() {
        assert_eq!(TI1::from(Some(true)).valid(), Some(true), "single point");
        assert_eq!(
            TI1::from(Some(false)).valid(),
            Some(false),
            "single point off"
        );
        assert_eq!(
            TI3::from(Some(DPI::On)).valid(),
            Some(DPI::On),
            "double point"
        );
        assert_eq!(TI3::from(None).valid(), None, "double point invalid");
    }

    #[test]
    fn counter_keeps_only_iv() {
        let mut c = TI15::from(Some(7));
        c.seq.set_ca(true);
        assert_eq!(c.good(), Some(7), "CA is not a quality flag");
        assert_eq!(TI15::from(None).valid(), None, "invalid counter");
    }
}
