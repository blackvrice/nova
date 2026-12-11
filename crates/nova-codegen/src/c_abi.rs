//! C ABI for fixed-width numbers and raw pointers from NOVA-106.
//! Distinct from Nova's private calling convention. A successful layout
//! query does not make a Nova nominal type eligible for C interop.
use crate::TargetSpec;
use nova_types::{struct_layout, StructField, StructLayout, StructRegistry, Type};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Extension {
    None,
    Sign,
    Zero,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CScalar {
    pub ty: Type,
    pub extension: Extension,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CSignature {
    pub parameters: Vec<CScalar>,
    /// Unit is allowed only in the return position and means C void.
    pub result: Option<CScalar>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CAbiError {
    UnsupportedTarget(TargetSpec),
    InvalidParameter(usize, Type),
    InvalidResult(Type),
    InvalidField(usize, Type),
    EmptyRecord,
    LayoutLimit(usize),
}

impl TargetSpec {
    fn check_c_target(self) -> Result<(), CAbiError> {
        match self {
            Self::WindowsX64Msvc | Self::LinuxX64Gnu => Ok(()),
            _ => Err(CAbiError::UnsupportedTarget(self)),
        }
    }

    fn c_scalar(self, ty: Type) -> Option<CScalar> {
        if !ty.c_scalar() {
            return None;
        }
        let extension = match (self, ty) {
            (Self::LinuxX64Gnu, Type::Int8 | Type::Int16) => Extension::Sign,
            (Self::LinuxX64Gnu, Type::UInt8 | Type::UInt16) => Extension::Zero,
            _ => Extension::None,
        };
        Some(CScalar { ty, extension })
    }

    pub fn c_signature(self, parameters: &[Type], result: Type) -> Result<CSignature, CAbiError> {
        self.check_c_target()?;
        let parameters = parameters
            .iter()
            .enumerate()
            .map(|(index, &ty)| {
                self.c_scalar(ty)
                    .ok_or(CAbiError::InvalidParameter(index, ty))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let result = if result == Type::Unit {
            None
        } else {
            Some(
                self.c_scalar(result)
                    .ok_or(CAbiError::InvalidResult(result))?,
            )
        };
        Ok(CSignature { parameters, result })
    }

    /// Natural alignment for an explicit, unpacked C record of scalar fields.
    /// Excludes empty C records, bitfields, flexible arrays and implicit packing.
    pub fn c_record_layout(self, fields: &[Type]) -> Result<StructLayout, CAbiError> {
        self.check_c_target()?;
        if fields.is_empty() {
            return Err(CAbiError::EmptyRecord);
        }
        if fields.len() > 1024 {
            return Err(CAbiError::LayoutLimit(1024));
        }
        let fields = fields
            .iter()
            .enumerate()
            .map(|(index, &ty)| {
                if !ty.c_scalar() {
                    return Err(CAbiError::InvalidField(index, ty));
                }
                Ok(StructField {
                    name: String::new(),
                    ty,
                    mutable: false,
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        struct_layout(&fields, &StructRegistry::new()).map_err(CAbiError::LayoutLimit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn c_signatures_require_explicitly_compatible_positions() {
        for target in [TargetSpec::LinuxX64Gnu, TargetSpec::WindowsX64Msvc] {
            assert_eq!(target.c_signature(&[], Type::Unit).unwrap().result, None);
            assert_eq!(
                target.c_signature(&[Type::Unit], Type::Unit),
                Err(CAbiError::InvalidParameter(0, Type::Unit))
            );
            let mut types = nova_types::TypeInterner::default();
            let id = types.intern(Type::Int32);
            for mutable in [false, true] {
                let pointer = Type::RawPointer {
                    pointee: id,
                    mutable,
                };
                let signature = target.c_signature(&[pointer], pointer).unwrap();
                assert_eq!(signature.parameters[0].extension, Extension::None);
                assert_eq!(signature.result, Some(signature.parameters[0]));
                let layout = target.c_record_layout(&[Type::UInt8, pointer]).unwrap();
                assert_eq!((layout.size, layout.align), (16, 8));
                assert_eq!(layout.offsets, [0, 8]);
            }
            for ty in [
                Type::Error,
                Type::Bool,
                Type::Char,
                Type::Function,
                Type::String,
                Type::Struct(nova_types::StructId(0)),
                Type::Array(id),
                Type::Span(id),
                Type::Shared(id),
                Type::Weak(id),
            ] {
                assert_eq!(
                    target.c_signature(&[Type::Int32, ty], Type::Unit),
                    Err(CAbiError::InvalidParameter(1, ty))
                );
                assert_eq!(
                    target.c_signature(&[], ty),
                    Err(CAbiError::InvalidResult(ty))
                );
                assert_eq!(
                    target.c_record_layout(&[ty]),
                    Err(CAbiError::InvalidField(0, ty))
                );
            }
            assert_eq!(target.c_record_layout(&[]), Err(CAbiError::EmptyRecord));
            assert_eq!(
                target.c_record_layout(&[Type::Int8; 1025]),
                Err(CAbiError::LayoutLimit(1024))
            );
        }
        for target in [TargetSpec::WindowsArm64, TargetSpec::LinuxArm64] {
            assert_eq!(
                target.c_signature(&[], Type::Unit),
                Err(CAbiError::UnsupportedTarget(target))
            );
            assert_eq!(
                target.c_record_layout(&[Type::Int32]),
                Err(CAbiError::UnsupportedTarget(target))
            );
        }
    }

    #[test]
    fn x64_c_signatures_classify_narrow_arguments_and_results() {
        for target in [TargetSpec::LinuxX64Gnu, TargetSpec::WindowsX64Msvc] {
            let layout = target
                .c_record_layout(&[Type::Int8, Type::UInt16, Type::Float64, Type::Int32])
                .unwrap();
            assert_eq!(
                (layout.size, layout.align, layout.offsets),
                (24, 8, vec![0, 2, 8, 16])
            );
            for (ty, linux) in [
                (Type::Int8, Extension::Sign),
                (Type::Int16, Extension::Sign),
                (Type::UInt8, Extension::Zero),
                (Type::UInt16, Extension::Zero),
                (Type::Int32, Extension::None),
                (Type::UInt64, Extension::None),
                (Type::Float32, Extension::None),
                (Type::Float64, Extension::None),
            ] {
                let extension = if target == TargetSpec::LinuxX64Gnu {
                    linux
                } else {
                    Extension::None
                };
                let sig = target.c_signature(&[ty], ty).unwrap();
                let scalar = CScalar { ty, extension };
                assert_eq!(sig.parameters, [scalar]);
                assert_eq!(sig.result, Some(scalar));
            }
        }
    }
}
