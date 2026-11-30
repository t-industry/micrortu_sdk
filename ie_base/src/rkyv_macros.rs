/// Implements rkyv `Portable`, `NoUndef`, `Archive` (with `Archived = Self`) and
/// `Serialize` for a plain-old-data type whose archived form is its own bytes.
///
/// ```ignore
/// unsafe_resolve_as!(M_ME_NB_1, r3, struct, i16_le, value, QDS, qds);
/// unsafe_resolve_as!(IobIdx, r_iob, tuple, rkyv::rend::u16_le, 0);
/// ```
///
/// Arguments: the type, a unique module name, `struct` or `tuple` (kept for
/// compatibility, unused), then every field as `archived type, field name`, in
/// declaration order.
///
/// The value is written whole. Fields are never written separately, because a
/// field of a `#[repr(packed)]` type is not aligned for the `rend` types and
/// writing it through them would be undefined behaviour.
///
/// # Safety
///
/// Checked at compile time:
/// - big-endian targets are rejected, so native bytes are little-endian bytes;
/// - the listed fields tile the type exactly (no padding, no missing or
///   duplicated field), and each field is as large as its archived type.
///
/// The caller must guarantee:
/// - the type is `#[repr(C)]`, `#[repr(C, packed)]` or `#[repr(transparent)]`,
///   with the same layout on every target (`Portable`);
/// - each field's native bytes equal its archived type's bytes on little
///   endian (e.g. `i16` / `i16_le`, or a `u8` newtype / itself), and field
///   types contain no padding and no `UnsafeCell`.
#[macro_export]
macro_rules! unsafe_resolve_as {
    ($t:ty, $m:ident, $res_type:ident, $($proxy:ty, $i:tt),* $(,)?) => { mod $m {
        use super::*;

        #[cfg(target_endian = "big")]
        compile_error!("Big endian machines are not supported. Code becomes a mess");

        // The listed fields must tile `$t` from offset 0 to its end. This proves
        // there is no padding between or after them (`NoUndef`), and that no
        // field is missing or listed twice.
        const _: () = {
            const fn size_of_pointee<T>(_: *const T) -> usize {
                ::core::mem::size_of::<T>()
            }
            let uninit = ::core::mem::MaybeUninit::<$t>::uninit();
            let base = uninit.as_ptr();
            let mut end = 0_usize;
            $(
                assert!(
                    ::core::mem::offset_of!($t, $i) == end,
                    concat!(
                        "unsafe_resolve_as!: field `", stringify!($i), "` of `", stringify!($t),
                        "` does not start where the previous one ends (padding, wrong order or duplicate)",
                    ),
                );
                // SAFETY: only computes the address of a field of a live local;
                // nothing is read and no reference is created.
                let size = size_of_pointee(unsafe { &raw const (*base).$i });
                assert!(
                    size == ::core::mem::size_of::<$proxy>(),
                    concat!(
                        "unsafe_resolve_as!: field `", stringify!($i), "` of `", stringify!($t),
                        "` differs in size from `", stringify!($proxy), "`",
                    ),
                );
                end += size;
            )*
            assert!(
                end == ::core::mem::size_of::<$t>(),
                concat!(
                    "unsafe_resolve_as!: the listed fields do not cover all of `", stringify!($t),
                    "` (missing field or trailing padding)",
                ),
            );
        };

        // SAFETY: layout is `repr(C)`/`repr(C, packed)`/`repr(transparent)` and has
        // no interior mutability (macro precondition); big endian is rejected above.
        unsafe impl ::rkyv::Portable for $t {}
        // SAFETY: the fields tile the type (checked above) and contain no padding
        // themselves (macro precondition).
        unsafe impl ::rkyv::traits::NoUndef for $t {}

        #[automatically_derived]
        impl ::rkyv::Archive for $t {
            type Archived = Self;
            type Resolver = ();

            #[inline]
            fn resolve(&self, (): Self::Resolver, out: ::rkyv::Place<Self::Archived>) {
                // rkyv aligns `out` for `Self`, and native bytes are the archived
                // bytes on little endian, so the value is copied as a whole.
                out.write(*self);
            }
        }

        #[automatically_derived]
        impl<__S: ::rkyv::rancor::Fallible + ?Sized> ::rkyv::Serialize<__S> for $t {
            #[inline]
            fn serialize(
                &self,
                _: &mut __S,
            ) -> ::core::result::Result<Self::Resolver, <__S as ::rkyv::rancor::Fallible>::Error> {
                ::core::result::Result::Ok(())
            }
        }
    }};
}

#[cfg(test)]
mod tests {
    use crate::*;
    use rkyv::rancor::Error;
    use zerocopy::IntoBytes;

    /// The archived form must be exactly the in-memory bytes, alone, as an
    /// array element (odd offsets) and as a field after a `u8`, and it must
    /// survive validated access.
    macro_rules! check {
        ($($t:ident { $($f:tt)* }),* $(,)?) => {$({
            let v = $t { $($f)* };
            let one = rkyv::to_bytes::<Error>(&v).unwrap();
            assert_eq!(one.as_slice(), v.as_bytes(), "single {v:?}");
            assert_eq!(*rkyv::access::<$t, Error>(&one).unwrap(), v, "access {v:?}");

            let pair = rkyv::to_bytes::<Error>(&[v, v]).unwrap();
            assert_eq!(pair.as_slice(), [v, v].as_bytes(), "array {v:?}");
            assert_eq!(rkyv::access::<[$t; 2], Error>(&pair).unwrap()[1], v, "access array {v:?}");

            let tagged = rkyv::to_bytes::<Error>(&(7_u8, v)).unwrap();
            assert_eq!(tagged[0], 7, "tag {v:?}");
            assert_eq!(&tagged[1..=v.as_bytes().len()], v.as_bytes(), "after u8 {v:?}");
        })*};
    }

    #[test]
    fn archived_bytes_are_native_bytes() {
        let qds = QDS { raw: RawQualityDescriptor(0x81) };
        let qos = QOS(RawQualifierOfSetpoint(0x85));
        check!(
            M_SP_NA_1 { value: SIQ { raw: RawQualityDescriptor(0x11) } },
            M_DP_NA_1 { value: DIQ { raw: RawQualityDescriptor(0x12) } },
            M_ME_NB_1 { value: -0x1234, qds },
            M_ME_NE_1 { value: -1.25, qds },
            TI136 { value: 0xDEAD_BEEF, qds },
            TI137 { value: -0x1234_5678, qds },
            TI138 { value: 0x0102_0304_0506_0708, qds },
            TI139 { value: -0x0102_0304_0506_0708, qds },
            M_IT_NA_1 { value: -7, seq: SequenceNotation(0xA3) },
            C_SC_NA_1 { value: SCO(RawQualifierOfCommand(0x81)) },
            C_DC_NA_1 { dco: DCO { raw: RawQualifierOfCommand(0x82) } },
            C_SE_NB_1 { value: -300, qos },
            C_SE_NC_1 { value: 3.5, qos },
            TI200 { value: 0xCAFE_F00D, qos },
            TI201 { value: -42, qos },
            TI202 { value: u64::MAX - 1, qos },
            TI203 { value: i64::MIN + 1, qos },
            P_ME_NC_1 { value: 0.5, qpm: QPM(0x41) },
            P_ME_NB_1 { value: 1000, qpm: QPM(0x42) },
        );
    }
}
