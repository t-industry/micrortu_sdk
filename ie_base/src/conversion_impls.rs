#[allow(unused_imports)]
use num::{Float as _, Num, ToPrimitive};

use crate::{measurement::DPI, qds::QualityDescriptorHolder, *};

enum ValueBridge {
    F32(f32),
    I64(i64),
    U64(u64),
}

impl<T: Num + ToPrimitive> TryUpdateFrom<T> for SmallIE {
    type Error = IEConversionError;

    /// A whole number converts as an integer, exactly also beyond `f32`'s
    /// precision; a number with a fraction as `f32` (`to_i64` alone would cut
    /// 2.5 to 2, even for a float type).
    fn try_update_from(&mut self, value: T) -> Result<(), Self::Error> {
        let bridge_val = match (value.to_i64(), value.to_u64(), value.to_f64()) {
            (Some(v), _, Some(f)) if v as f64 == f => ValueBridge::I64(v),
            (_, Some(v), Some(f)) if v as f64 == f => ValueBridge::U64(v),
            (_, _, Some(f)) => ValueBridge::F32(f as f32),
            _ => return Err(IEConversionError),
        };

        self.apply_bridge_value(bridge_val)
    }
}

impl SmallIE {
    /// Updates from `u64` or `i64` or `f32`. A double point or command (TI3,
    /// TI46) takes its code, 0 to 3 (1 = OFF, 2 = ON).
    pub fn try_update_from_str(&mut self, value: &str) -> Result<(), crate::ParseError> {
        let bridge_val = if let Ok(v) = value.parse::<u64>() {
            ValueBridge::U64(v)
        } else if let Ok(v) = value.parse::<i64>() {
            ValueBridge::I64(v)
        } else if let Ok(v) = value.parse::<f32>() {
            ValueBridge::F32(v)
        } else {
            return Err(crate::ParseError);
        };
        self.apply_bridge_value(bridge_val)
            .map_err(|_| crate::ParseError)
    }

    #[inline]
    pub fn update_from(&mut self, other: &Self) {
        if core::mem::discriminant(self) == core::mem::discriminant(&other) {
            *self = *other;
            return;
        }

        let bridge_val = other.extract_bridge_value();
        let qds = other.extract_qds();
        let qoc = other.extract_qoc();
        let qos = other.extract_qos();

        if !self.update_state_from(other) {
            // a value the type can't take (a double point's code above 3)
            // leaves it unchanged
            _ = self.apply_bridge_value(bridge_val);
        }

        if let Some(q) = qds {
            self.apply_qds(&q);
        }

        if let Some(qoc) = qoc {
            self.apply_qoc(&qoc);
        }

        if let Some(qos) = qos {
            self.apply_qos(&qos);
        }
    }
}

impl TryUpdateFrom<Self> for SmallIE {
    type Error = core::convert::Infallible;

    fn try_update_from(&mut self, value: Self) -> Result<(), Self::Error> {
        self.update_from(&value);
        Ok(())
    }
}

impl SmallIE {
    #[inline(always)]
    pub fn change_typecode(&mut self, new: u8) -> Result<(), InvalidIeType> {
        IeType::new(new).map(|new| self.change_type(new))
    }
    #[inline(always)]
    pub fn change_type(&mut self, new: IeType) {
        let mut value = Self::default_for_type(new);
        value.update_from(self);
        *self = value;
    }

    #[must_use]
    #[inline(always)]
    pub fn update_element_with<T: crate::generic_ie::IEMeta>(element: T, value: &Self) -> T {
        let mut this: Self = element.into();
        this.update_from(value);
        this.extract_ti().expect("We just set this value")
    }

    /// Single (TI1, TI45) and double (TI3, TI46) points and commands convert by
    /// state: a single one is 0 = OFF, 1 = ON, a double one 1 = OFF, 2 = ON
    /// (IEC 60870-5-101, 7.2.6.1, 7.2.6.2, 7.2.6.15, 7.2.6.16). A double one
    /// that is neither (0 or 3) leaves a single one unchanged. `false` if the
    /// two aren't such a pair: then the value converts as a number.
    fn update_state_from(&mut self, other: &Self) -> bool {
        let (on, from_single) = match other {
            Self::TI1(ie) => (Some(ie.value.spi()), true),
            Self::TI45(ie) => (Some(ie.value.scs()), true),
            Self::TI3(ie) => match ie.value.dpi() {
                DPI::Off => (Some(false), false),
                DPI::On => (Some(true), false),
                DPI::Indeterminate1 | DPI::Indeterminate2 => (None, false),
            },
            Self::TI46(ie) => match ie.dco.dcs() {
                DCS::Off => (Some(false), false),
                DCS::On => (Some(true), false),
                DCS::NotPermitted1 | DCS::NotPermitted2 => (None, false),
            },
            _ => return false,
        };
        match self {
            // single to single, double to double: the value is the same
            Self::TI1(_) | Self::TI45(_) if from_single => return false,
            Self::TI3(_) | Self::TI46(_) if !from_single => return false,
            Self::TI1(ie) => {
                if let Some(on) = on {
                    _ = ie.value.set_spi(on);
                }
            }
            Self::TI45(ie) => {
                if let Some(on) = on {
                    ie.value.set_scs(on);
                }
            }
            Self::TI3(ie) => {
                if let Some(on) = on {
                    _ = ie.value.set_dpi(if on { DPI::On } else { DPI::Off });
                }
            }
            Self::TI46(ie) => {
                if let Some(on) = on {
                    _ = ie.dco.set_dcs(if on { DCS::On } else { DCS::Off });
                }
            }
            _ => return false,
        }
        true
    }

    fn extract_bridge_value(&self) -> ValueBridge {
        match self {
            Self::TI1(ie) => ValueBridge::U64(ie.value.spi() as u64),
            Self::TI3(ie) => ValueBridge::U64(ie.value.dpi() as u64),
            Self::TI11(ie) => ValueBridge::I64(ie.value as i64),
            Self::TI13(ie) => ValueBridge::F32(ie.value),
            Self::TI15(ie) => ValueBridge::I64(ie.value as i64),
            Self::TI45(ie) => ValueBridge::U64(ie.value.scs() as u64),
            Self::TI46(ie) => ValueBridge::U64(ie.dco.dcs() as u64),
            Self::TI49(ie) => ValueBridge::I64(ie.value as i64),
            Self::TI50(ie) => ValueBridge::F32(ie.value),
            Self::TI111(ie) => ValueBridge::I64(ie.value as i64),
            Self::TI112(ie) => ValueBridge::F32(ie.value),
            Self::TI136(ie) => ValueBridge::U64(ie.value as u64),
            Self::TI137(ie) => ValueBridge::I64(ie.value as i64),
            Self::TI138(ie) => ValueBridge::U64(ie.value),
            Self::TI139(ie) => ValueBridge::I64(ie.value),
            Self::TI200(ie) => ValueBridge::U64(ie.value as u64),
            Self::TI201(ie) => ValueBridge::I64(ie.value as i64),
            Self::TI202(ie) => ValueBridge::U64(ie.value),
            Self::TI203(ie) => ValueBridge::I64(ie.value as i64),
        }
    }

    /// Sets the value. A double point or command (TI3, TI46) takes its code,
    /// as [`Self::extract_bridge_value`] gives it: 0 to 3, 1 = OFF, 2 = ON;
    /// anything else is an error.
    #[inline]
    fn apply_bridge_value(&mut self, bridge: ValueBridge) -> Result<(), IEConversionError> {
        /// `v` clamped to `min..=max`; beyond `i64::MAX` it is `max` (`as i64`
        /// would wrap it to a negative number).
        #[inline(always)]
        fn uclamp<T: Into<i64> + TryFrom<i64>>(v: u64, min: T, max: T) -> T {
            let v = i64::try_from(v).unwrap_or(i64::MAX);
            match v.clamp(min.into(), max.into()).try_into() {
                Ok(v) => v,
                Err(_e) => unreachable!(),
            }
        }
        #[inline(always)]
        fn iclamp<T: Into<i64> + TryFrom<i64>>(v: i64, min: T, max: T) -> T {
            match v.clamp(min.into(), max.into()).try_into() {
                Ok(v) => v,
                Err(_e) => unreachable!(),
            }
        }

        /// The code of a double point or command, 0 to 3.
        fn double_code(bridge: ValueBridge) -> Result<u8, IEConversionError> {
            let code = match bridge {
                ValueBridge::U64(v) => u8::try_from(v).ok(),
                ValueBridge::I64(v) => u8::try_from(v).ok(),
                ValueBridge::F32(v) if (0.0..=3.0).contains(&v) && v == (v as u8) as f32 => {
                    Some(v as u8)
                }
                ValueBridge::F32(_) => None,
            };
            code.filter(|c| *c <= 3).ok_or(IEConversionError)
        }

        match (self, bridge) {
            (Self::TI1(ie), ValueBridge::U64(v)) => _ = ie.value.set_spi(v != 0),
            (Self::TI1(ie), ValueBridge::I64(v)) => _ = ie.value.set_spi(v != 0),
            (Self::TI1(ie), ValueBridge::F32(v)) => _ = ie.value.set_spi(v != 0.0),
            (Self::TI3(ie), b) => {
                let dpi = DPI::try_from(double_code(b)?).map_err(|_| IEConversionError)?;
                _ = ie.value.set_dpi(dpi);
            }
            (Self::TI11(ie), ValueBridge::U64(v)) => ie.value = uclamp(v, i16::MIN, i16::MAX),
            (Self::TI11(ie), ValueBridge::I64(v)) => ie.value = iclamp(v, i16::MIN, i16::MAX),
            (Self::TI11(ie), ValueBridge::F32(v)) => ie.value = v as i16,
            (Self::TI13(ie), ValueBridge::U64(v)) => ie.value = v as f32,
            (Self::TI13(ie), ValueBridge::I64(v)) => ie.value = v as f32,
            (Self::TI13(ie), ValueBridge::F32(v)) => ie.value = v,
            (Self::TI15(ie), ValueBridge::U64(v)) => ie.value = uclamp(v, i32::MIN, i32::MAX),
            (Self::TI15(ie), ValueBridge::I64(v)) => ie.value = iclamp(v, i32::MIN, i32::MAX),
            (Self::TI15(ie), ValueBridge::F32(v)) => ie.value = v as i32,
            (Self::TI45(ie), ValueBridge::U64(v)) => ie.value.set_scs(v != 0),
            (Self::TI45(ie), ValueBridge::I64(v)) => ie.value.set_scs(v != 0),
            (Self::TI45(ie), ValueBridge::F32(v)) => ie.value.set_scs(v != 0.0),
            (Self::TI46(ie), b) => {
                let dcs = DCS::try_from(double_code(b)?).map_err(|_| IEConversionError)?;
                _ = ie.dco.set_dcs(dcs);
            }
            (Self::TI49(ie), ValueBridge::U64(v)) => ie.value = uclamp(v, i16::MIN, i16::MAX),
            (Self::TI49(ie), ValueBridge::I64(v)) => ie.value = iclamp(v, i16::MIN, i16::MAX),
            (Self::TI49(ie), ValueBridge::F32(v)) => ie.value = v as i16,
            (Self::TI50(ie), ValueBridge::F32(v)) => ie.value = v,
            (Self::TI50(ie), ValueBridge::U64(v)) => ie.value = v as f32,
            (Self::TI50(ie), ValueBridge::I64(v)) => ie.value = v as f32,
            (Self::TI111(ie), ValueBridge::U64(v)) => ie.value = uclamp(v, i16::MIN, i16::MAX),
            (Self::TI111(ie), ValueBridge::I64(v)) => ie.value = iclamp(v, i16::MIN, i16::MAX),
            (Self::TI111(ie), ValueBridge::F32(v)) => ie.value = v as i16,
            (Self::TI112(ie), ValueBridge::F32(v)) => ie.value = v,
            (Self::TI112(ie), ValueBridge::U64(v)) => ie.value = v as f32,
            (Self::TI112(ie), ValueBridge::I64(v)) => ie.value = v as f32,

            (Self::TI136(ie), ValueBridge::U64(v)) => ie.value = uclamp(v, 0, u32::MAX),
            (Self::TI137(ie), ValueBridge::U64(v)) => ie.value = uclamp(v, i32::MIN, i32::MAX),
            (Self::TI138(ie), ValueBridge::U64(v)) => ie.value = v,
            (Self::TI139(ie), ValueBridge::U64(v)) => ie.value = v.clamp(0, i64::MAX as u64) as i64,
            (Self::TI200(ie), ValueBridge::U64(v)) => ie.value = uclamp(v, 0, u32::MAX),
            (Self::TI201(ie), ValueBridge::U64(v)) => ie.value = uclamp(v, i32::MIN, i32::MAX),
            (Self::TI202(ie), ValueBridge::U64(v)) => ie.value = v,
            (Self::TI203(ie), ValueBridge::U64(v)) => ie.value = v.clamp(0, i64::MAX as u64) as i64,
            (Self::TI136(ie), ValueBridge::I64(v)) => ie.value = iclamp(v, 0, u32::MAX),
            (Self::TI137(ie), ValueBridge::I64(v)) => ie.value = iclamp(v, i32::MIN, i32::MAX),
            (Self::TI138(ie), ValueBridge::I64(v)) => ie.value = v.clamp(0, i64::MAX) as u64,
            (Self::TI139(ie), ValueBridge::I64(v)) => ie.value = v,
            (Self::TI200(ie), ValueBridge::I64(v)) => ie.value = iclamp(v, 0, u32::MAX) as u32,
            (Self::TI201(ie), ValueBridge::I64(v)) => ie.value = iclamp(v, i32::MIN, i32::MAX),
            (Self::TI202(ie), ValueBridge::I64(v)) => ie.value = v.clamp(0, i64::MAX) as u64,
            (Self::TI203(ie), ValueBridge::I64(v)) => ie.value = v,

            (Self::TI136(ie), ValueBridge::F32(v)) => ie.value = v as _,
            (Self::TI137(ie), ValueBridge::F32(v)) => ie.value = v as _,
            (Self::TI138(ie), ValueBridge::F32(v)) => ie.value = v as _,
            (Self::TI139(ie), ValueBridge::F32(v)) => ie.value = v as _,
            (Self::TI200(ie), ValueBridge::F32(v)) => ie.value = v as _,
            (Self::TI201(ie), ValueBridge::F32(v)) => ie.value = v as _,
            (Self::TI202(ie), ValueBridge::F32(v)) => ie.value = v as _,
            (Self::TI203(ie), ValueBridge::F32(v)) => ie.value = v as _,
        }
        Ok(())
    }

    fn extract_qoc(&self) -> Option<crate::RawQualifierOfCommand> {
        match self {
            Self::TI45(ie) => Some(ie.value.qoc_raw()),
            Self::TI46(ie) => Some(ie.dco.qoc_raw()),
            _ => None,
        }
    }

    fn extract_qos(&self) -> Option<crate::RawQualifierOfSetpoint> {
        match self {
            Self::TI49(ie) => Some(ie.qos.0),
            Self::TI50(ie) => Some(ie.qos.0),
            Self::TI200(ie) => Some(ie.qos.0),
            Self::TI201(ie) => Some(ie.qos.0),
            Self::TI202(ie) => Some(ie.qos.0),
            Self::TI203(ie) => Some(ie.qos.0),
            _ => None,
        }
    }

    fn extract_qds(&self) -> Option<crate::RawQualityDescriptor> {
        match self {
            Self::TI1(ie) => Some(ie.value.qds_raw()),
            Self::TI3(ie) => Some(ie.value.qds_raw()),
            Self::TI11(ie) => Some(ie.qds.raw),
            Self::TI13(ie) => Some(ie.qds.raw),
            Self::TI15(ie) => Some(if ie.seq.iv() {
                RawQualityDescriptor::INVALID
            } else {
                RawQualityDescriptor(0)
            }),
            Self::TI136(ie) => Some(ie.qds.raw),
            Self::TI137(ie) => Some(ie.qds.raw),
            Self::TI138(ie) => Some(ie.qds.raw),
            Self::TI139(ie) => Some(ie.qds.raw),
            Self::TI45(_)
            | Self::TI46(_)
            | Self::TI49(_)
            | Self::TI50(_)
            | Self::TI111(_)
            | Self::TI112(_)
            | Self::TI200(_)
            | Self::TI201(_)
            | Self::TI202(_)
            | Self::TI203(_) => None,
        }
    }

    fn apply_qds(&mut self, qds: &dyn QualityDescriptor) {
        match self {
            Self::TI1(ie) => ie.value.update_from(qds),
            Self::TI3(ie) => ie.value.update_from(qds),
            Self::TI11(ie) => ie.qds.update_from(qds),
            Self::TI13(ie) => ie.qds.update_from(qds),
            Self::TI15(ie) => ie.seq.update_from(qds),
            Self::TI136(ie) => ie.qds.update_from(qds),
            Self::TI137(ie) => ie.qds.update_from(qds),
            Self::TI138(ie) => ie.qds.update_from(qds),
            Self::TI139(ie) => ie.qds.update_from(qds),
            Self::TI45(_)
            | Self::TI46(_)
            | Self::TI49(_)
            | Self::TI50(_)
            | Self::TI111(_)
            | Self::TI112(_)
            | Self::TI200(_)
            | Self::TI201(_)
            | Self::TI202(_)
            | Self::TI203(_) => (),
        }
    }

    fn apply_qoc(&mut self, raw: &dyn QualifierOfCommand) {
        match self {
            Self::TI45(ie) => ie.value.update_from(raw),
            Self::TI46(ie) => ie.dco.update_from(raw),
            Self::TI1(_)
            | Self::TI3(_)
            | Self::TI11(_)
            | Self::TI13(_)
            | Self::TI15(_)
            | Self::TI49(_)
            | Self::TI50(_)
            | Self::TI111(_)
            | Self::TI112(_)
            | Self::TI136(_)
            | Self::TI137(_)
            | Self::TI138(_)
            | Self::TI139(_)
            | Self::TI200(_)
            | Self::TI201(_)
            | Self::TI202(_)
            | Self::TI203(_) => (),
        }
    }

    fn apply_qos(&mut self, raw: &dyn QualifierOfSetpoint) {
        match self {
            Self::TI49(ie) => ie.qos.update_from(raw),
            Self::TI50(ie) => ie.qos.update_from(raw),
            Self::TI200(ie) => ie.qos.update_from(raw),
            Self::TI201(ie) => ie.qos.update_from(raw),
            Self::TI202(ie) => ie.qos.update_from(raw),
            Self::TI203(ie) => ie.qos.update_from(raw),
            Self::TI1(_)
            | Self::TI3(_)
            | Self::TI11(_)
            | Self::TI13(_)
            | Self::TI15(_)
            | Self::TI45(_)
            | Self::TI46(_)
            | Self::TI111(_)
            | Self::TI112(_)
            | Self::TI136(_)
            | Self::TI137(_)
            | Self::TI138(_)
            | Self::TI139(_) => (),
        }
    }
}

macro_rules! try_update_from_smie {
    ($($typ:ident,)*) => {
        $(
            impl TryUpdateFrom<SmallIE> for $typ {
                type Error = ::core::convert::Infallible;

                fn try_update_from(&mut self, value: SmallIE) -> Result<(), Self::Error> {
                    *self = SmallIE::update_element_with(*self, &value);
                    Ok(())
                }
            }
        )*
    }
}

try_update_from_smie!(
    TI1, TI3, TI11, TI13, TI15, TI45, TI46, TI49, TI50, TI111, TI112, TI136, TI137, TI138, TI139,
    TI200, TI201, TI202, TI203,
);

mod impl_bool {
    use super::*;

    impl TryFrom<SmallIE> for bool {
        type Error = IEConversionError;

        fn try_from(value: SmallIE) -> Result<Self, Self::Error> {
            match value {
                SmallIE::TI1(ie) => Ok(ie.value.spi()),
                SmallIE::TI45(ie) => Ok(ie.value.scs()),
                SmallIE::TI3(ie) => match ie.value.dpi() {
                    DPI::Off => Ok(false),
                    DPI::On => Ok(true),
                    _ => Err(IEConversionError),
                },
                _ => Err(IEConversionError {}),
            }
        }
    }
    impl From<bool> for C_SC_NA_1 {
        fn from(value: bool) -> Self {
            let mut res = Self::default();
            res.value.set_scs(value);
            res
        }
    }
    impl From<bool> for M_SP_NA_1 {
        fn from(value: bool) -> Self {
            Self {
                value: *SIQ::default().set_spi(value),
            }
        }
    }
    impl From<bool> for DPI {
        fn from(value: bool) -> Self {
            if value {
                Self::On
            } else {
                Self::Off
            }
        }
    }
}

mod impl_u32 {
    use super::*;

    impl TryFrom<SmallIE> for u32 {
        type Error = IEConversionError;
        #[allow(clippy::useless_conversion)]
        fn try_from(value: SmallIE) -> Result<Self, Self::Error> {
            match value {
                SmallIE::TI1(v) => Ok(v.value.spi().into()),
                SmallIE::TI3(v) => Ok(v.value.dpi() as Self),
                SmallIE::TI45(v) => Ok(v.value.scs().into()),
                SmallIE::TI46(v) => Ok(v.dco.dcs() as Self),
                SmallIE::TI49(v) => v.value.try_into().map_err(|_| IEConversionError),
                SmallIE::TI11(v) => v.value.try_into().map_err(|_| IEConversionError),
                SmallIE::TI15(v) => v.value.try_into().map_err(|_| IEConversionError),
                SmallIE::TI111(v) => v.value.try_into().map_err(|_| IEConversionError),
                SmallIE::TI136(v) => v.value.try_into().map_err(|_| IEConversionError),
                SmallIE::TI137(v) => v.value.try_into().map_err(|_| IEConversionError),
                SmallIE::TI138(v) => v.value.try_into().map_err(|_| IEConversionError),
                SmallIE::TI139(v) => v.value.try_into().map_err(|_| IEConversionError),
                SmallIE::TI200(v) => v.value.try_into().map_err(|_| IEConversionError),
                SmallIE::TI201(v) => v.value.try_into().map_err(|_| IEConversionError),
                SmallIE::TI202(v) => v.value.try_into().map_err(|_| IEConversionError),
                SmallIE::TI203(v) => v.value.try_into().map_err(|_| IEConversionError),
                SmallIE::TI13(_) | SmallIE::TI50(_) | SmallIE::TI112(_) => Err(IEConversionError),
            }
        }
    }

    impl From<M_DP_NA_1> for u32 {
        fn from(value: M_DP_NA_1) -> Self {
            value.value.dpi() as Self
        }
    }
}

mod impl_u8 {
    use crate::DCO;

    use super::*;

    impl TryFrom<u8> for TI3 {
        type Error = IEConversionError;

        fn try_from(value: u8) -> Result<Self, Self::Error> {
            Ok(Self {
                value: *DIQ::default()
                    .set_dpi(DPI::try_from(value).map_err(|_| IEConversionError)?),
            })
        }
    }

    impl TryFrom<u8> for TI46 {
        type Error = IEConversionError;

        fn try_from(value: u8) -> Result<Self, Self::Error> {
            Ok(Self {
                dco: *DCO::default().set_dcs(DCS::try_from(value).map_err(|_| IEConversionError)?),
            })
        }
    }
}

mod impl_f32 {
    use super::*;

    impl From<SmallIE> for f32 {
        fn from(value: SmallIE) -> Self {
            match value {
                SmallIE::TI1(ie) if ie.value.spi() => 1.0,
                SmallIE::TI1(_) => 0.0,
                SmallIE::TI3(ie) => (ie.value.dpi() as u8).to_f32().unwrap_or_default(),
                SmallIE::TI11(ie) => ie.value as _,
                SmallIE::TI13(ie) => ie.value,
                SmallIE::TI15(ie) => ie.value as _,
                SmallIE::TI45(ie) if ie.value.scs() => 1.0,
                SmallIE::TI45(_) => 0.0,
                SmallIE::TI46(ie) => (ie.dco.dcs() as u8).to_f32().unwrap_or_default(),
                SmallIE::TI49(ie) => ie.value as _,
                SmallIE::TI50(ie) => ie.value,
                SmallIE::TI111(ie) => ie.value as _,
                SmallIE::TI112(ie) => ie.value,
                SmallIE::TI136(ie) => ie.value as _,
                SmallIE::TI137(ie) => ie.value as _,
                SmallIE::TI138(ie) => ie.value as _,
                SmallIE::TI139(ie) => ie.value as _,
                SmallIE::TI200(ie) => ie.value as _,
                SmallIE::TI201(ie) => ie.value as _,
                SmallIE::TI202(ie) => ie.value as _,
                SmallIE::TI203(ie) => ie.value as _,
            }
        }
    }

    impl TryFrom<f32> for M_SP_NA_1 {
        type Error = IEConversionError;
        fn try_from(value: f32) -> Result<Self, Self::Error> {
            if value.fract() != 0.0 || !(0.0..=1.0).contains(&value) {
                return Err(IEConversionError);
            }
            Ok(Self::from(value != 0.0))
        }
    }

    impl TryFrom<f32> for M_DP_NA_1 {
        type Error = IEConversionError;
        fn try_from(value: f32) -> Result<Self, Self::Error> {
            if value.fract() != 0.0 || !(0.0..=255.0).contains(&value) {
                return Err(IEConversionError);
            }
            Self::try_from(value as u8)
        }
    }

    impl TryFrom<f32> for C_SC_NA_1 {
        type Error = IEConversionError;
        fn try_from(value: f32) -> Result<Self, Self::Error> {
            if value.fract() != 0.0 || !(0.0..=1.0).contains(&value) {
                return Err(IEConversionError);
            }
            Ok(Self::from(value != 0.0))
        }
    }

    impl TryFrom<f32> for TI46 {
        type Error = IEConversionError;
        fn try_from(value: f32) -> Result<Self, Self::Error> {
            if value.fract() != 0.0 || !(0.0..=255.0).contains(&value) {
                return Err(IEConversionError);
            }
            Self::try_from(value as u8)
        }
    }

    macro_rules! impl_from_f32_for_ie {
    ($($typ:ident,)*) => {
        $(
            impl From<f32> for $typ {
                fn from(value: f32) -> Self {
                    Self {
                        value: value as _,
                        ..Default::default()
                    }
                }
            }
        )*
    }
}

    impl_from_f32_for_ie!(
        M_ME_NE_1, M_IT_NA_1, C_SE_NB_1, C_SE_NC_1, M_ME_NB_1, P_ME_NB_1, P_ME_NC_1, TI136, TI137,
        TI138, TI139, TI200, TI201, TI202, TI203,
    );
}

#[cfg(test)]
mod tests {
    use crate::{DCS, IeType, SmallIE, TryUpdateFrom, measurement::DPI};

    /// The raw value of a single or double point or command, or of TI13.
    fn code(ie: &SmallIE) -> f32 {
        match ie {
            SmallIE::TI1(m) => u8::from(m.value.spi()).into(),
            SmallIE::TI3(m) => (m.value.dpi() as u8).into(),
            SmallIE::TI45(m) => u8::from(m.value.scs()).into(),
            SmallIE::TI46(m) => (m.dco.dcs() as u8).into(),
            SmallIE::TI13(m) => m.value,
            other => panic!("{other:?}"),
        }
    }

    fn with_code(ty: IeType, code: u8) -> SmallIE {
        let mut ie = SmallIE::default_for_type(ty);
        match &mut ie {
            SmallIE::TI1(m) => _ = m.value.set_spi(code != 0),
            SmallIE::TI3(m) => _ = m.value.set_dpi(DPI::try_from(code).unwrap()),
            SmallIE::TI45(m) => m.value.set_scs(code != 0),
            SmallIE::TI46(m) => _ = m.dco.set_dcs(DCS::try_from(code).unwrap()),
            other => panic!("{other:?}"),
        }
        ie
    }

    #[test]
    fn double_points_take_their_code() {
        for ty in [IeType::TI3, IeType::TI46] {
            for c in 0..=3u8 {
                let mut ie = with_code(ty, (c + 1) % 4);
                ie.try_update_from(c).unwrap();
                assert_eq!(code(&ie), f32::from(c), "{ty:?} from {c}");
                let mut ie = with_code(ty, (c + 1) % 4);
                ie.try_update_from_str(&c.to_string()).unwrap();
                assert_eq!(code(&ie), f32::from(c), "{ty:?} from \"{c}\"");
            }
            // 1 = OFF, 2 = ON
            let mut ie = with_code(ty, 0);
            ie.try_update_from(2.0f32).unwrap();
            assert_eq!(code(&ie), 2.0);
            ie.try_update_from_str("1.0").unwrap();
            assert_eq!(code(&ie), 1.0);
            // no such code: an error, the value unchanged
            for bad in ["4", "-1", "1.5", "300"] {
                assert!(ie.try_update_from_str(bad).is_err(), "{ty:?} from {bad}");
            }
            assert!(ie.try_update_from(4u8).is_err());
            assert!(ie.try_update_from(-1i32).is_err());
            assert!(ie.try_update_from(0.5f32).is_err());
            assert_eq!(code(&ie), 1.0);
        }
    }

    #[test]
    fn double_points_keep_their_code() {
        for c in 0..=3u8 {
            // TI3 <-> TI46
            let mut ie = with_code(IeType::TI3, c);
            ie.change_type(IeType::TI46);
            assert_eq!(code(&ie), f32::from(c));
            ie.change_type(IeType::TI3);
            assert_eq!(code(&ie), f32::from(c));
            // through a number and back
            ie.change_type(IeType::TI13);
            assert_eq!(code(&ie), f32::from(c));
            ie.change_type(IeType::TI46);
            assert_eq!(code(&ie), f32::from(c));
        }
    }

    /// The value of a number type, as f64.
    fn number(ie: &SmallIE) -> f64 {
        match *ie {
            SmallIE::TI11(m) => m.value.into(),
            SmallIE::TI13(m) => m.value.into(),
            SmallIE::TI49(m) => m.value.into(),
            SmallIE::TI50(m) => m.value.into(),
            SmallIE::TI111(m) => m.value.into(),
            SmallIE::TI112(m) => m.value.into(),
            SmallIE::TI201(m) => m.value.into(),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn floats_keep_their_fraction() {
        for ty in [IeType::TI13, IeType::TI50, IeType::TI112] {
            let mut ie = SmallIE::default_for_type(ty);
            ie.try_update_from(2.5f32).unwrap();
            assert_eq!(number(&ie), 2.5, "{ty:?}");
            ie.try_update_from(-0.25f64).unwrap();
            assert_eq!(number(&ie), -0.25, "{ty:?}");
            ie.try_update_from(7u8).unwrap();
            assert_eq!(number(&ie), 7.0, "{ty:?}");
        }
        // integer types cut the fraction, toward zero, and keep the sign
        for ty in [IeType::TI11, IeType::TI49, IeType::TI111, IeType::TI201] {
            let mut ie = SmallIE::default_for_type(ty);
            ie.try_update_from(2.7f32).unwrap();
            assert_eq!(number(&ie), 2.0, "{ty:?}");
            ie.try_update_from(-2.7f32).unwrap();
            assert_eq!(number(&ie), -2.0, "{ty:?}");
        }
        // a negative float into a TI49 by type change
        let mut ie = SmallIE::TI13((-5.5f32).into());
        ie.change_type(IeType::TI49);
        assert_eq!(number(&ie), -5.0);
    }

    #[test]
    fn integers_stay_exact() {
        let mut ie = SmallIE::default_for_type(IeType::TI202);
        ie.try_update_from(u64::MAX).unwrap();
        assert!(matches!(ie, SmallIE::TI202(m) if { m.value } == u64::MAX));
        ie.try_update_from((1u64 << 53) + 1).unwrap();
        assert!(matches!(ie, SmallIE::TI202(m) if { m.value } == (1 << 53) + 1));
        let mut ie = SmallIE::default_for_type(IeType::TI203);
        ie.try_update_from(i64::MIN).unwrap();
        assert!(matches!(ie, SmallIE::TI203(m) if { m.value } == i64::MIN));
        ie.try_update_from(3.0f32).unwrap();
        assert!(matches!(ie, SmallIE::TI203(m) if { m.value } == 3));
    }

    #[test]
    fn large_unsigned_values_saturate() {
        let big = [u64::MAX, 1 << 63];
        for v in big {
            let mut ie = SmallIE::default_for_type(IeType::TI49);
            ie.try_update_from(v).unwrap();
            assert_eq!(number(&ie), f64::from(i16::MAX), "TI49 from {v}");
            let mut ie = SmallIE::default_for_type(IeType::TI201);
            ie.try_update_from(v).unwrap();
            assert_eq!(number(&ie), f64::from(i32::MAX), "TI201 from {v}");
            let mut ie = SmallIE::default_for_type(IeType::TI200);
            ie.try_update_from(v).unwrap();
            assert!(
                matches!(ie, SmallIE::TI200(m) if { m.value } == u32::MAX),
                "TI200 from {v}"
            );
            // by type change, from a u64 type
            let mut ie = SmallIE::default_for_type(IeType::TI202);
            ie.try_update_from(v).unwrap();
            ie.change_type(IeType::TI111);
            assert_eq!(number(&ie), f64::from(i16::MAX), "TI202 {v} -> TI111");
        }
        // within range: unchanged
        let mut ie = SmallIE::default_for_type(IeType::TI49);
        ie.try_update_from(1234u64).unwrap();
        assert_eq!(number(&ie), 1234.0);
    }

    #[test]
    fn single_and_double_convert_by_state() {
        for single in [IeType::TI1, IeType::TI45] {
            for double in [IeType::TI3, IeType::TI46] {
                // OFF and ON both ways
                for (s, d) in [(0u8, 1u8), (1, 2)] {
                    let mut ie = with_code(single, s);
                    ie.change_type(double);
                    assert_eq!(code(&ie), f32::from(d), "{single:?} {s} -> {double:?}");
                    ie.change_type(single);
                    assert_eq!(code(&ie), f32::from(s), "{double:?} {d} -> {single:?}");
                }
                // neither OFF nor ON: the single one keeps its state
                for d in [0u8, 3] {
                    for s in [0u8, 1] {
                        let mut ie = with_code(single, s);
                        ie.update_from(&with_code(double, d));
                        assert_eq!(code(&ie), f32::from(s), "{double:?} {d} -> {single:?} {s}");
                    }
                }
            }
        }
    }
}
