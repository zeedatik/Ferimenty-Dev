//! Mascara de bits de integridad RE-17 / DD-10, version 1 (docs/19 RE-17, docs/18 §10.8).
//!
//! Las posiciones son un contrato: nunca se reordenan ni se reutilizan; un bit nuevo exige `MASK_VERSION + 1`.
//! El cliente la envia como entero; el servidor rechaza versiones y bits desconocidos. Ausencia o caducidad
//! del dato NO equivalen a fallo (CLOUD-C1 H-06): eso lo decide quien lee, no este modulo.

/// Version de la mascara (`mascara_v` en Mongo y en la API).
pub const MASK_VERSION: u32 = 1;

/// Bits de la mascara v1, en el orden de docs/19 RE-17.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntegrityFlag {
    /// Bit 0: la firma minisign del manifiesto o del paquete P1 no verifica.
    SigInvalid = 0,
    /// Bit 1: el hash del paquete P1 no coincide con el manifiesto.
    PackHashMismatch = 1,
    /// Bit 2: depurador detectado.
    DebuggerSeen = 2,
    /// Bit 3: variables `DYLD_*` de inyeccion presentes.
    DyldEnv = 3,
    /// Bit 4: reloj manipulado.
    ClockTamper = 4,
    /// Bit 5: build o hash fuera del manifiesto oficial (con DD-14 no significa «sin firma de codigo»).
    UnsignedBuild = 5,
}

impl IntegrityFlag {
    pub const ALL: [IntegrityFlag; 6] = [
        IntegrityFlag::SigInvalid,
        IntegrityFlag::PackHashMismatch,
        IntegrityFlag::DebuggerSeen,
        IntegrityFlag::DyldEnv,
        IntegrityFlag::ClockTamper,
        IntegrityFlag::UnsignedBuild,
    ];

    pub const fn bit(self) -> u32 {
        1 << (self as u32)
    }

    pub const fn name(self) -> &'static str {
        match self {
            IntegrityFlag::SigInvalid => "sig_invalid",
            IntegrityFlag::PackHashMismatch => "pack_hash_mismatch",
            IntegrityFlag::DebuggerSeen => "debugger_seen",
            IntegrityFlag::DyldEnv => "dyld_env",
            IntegrityFlag::ClockTamper => "clock_tamper",
            IntegrityFlag::UnsignedBuild => "unsigned_build",
        }
    }
}

/// Valor maximo valido de la mascara v1 (6 bits).
pub const MASK_MAX: u32 = 63;

/// Mascara validada.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct IntegrityMask(u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaskError {
    UnsupportedVersion(u32),
    UnknownBits(u32),
}

impl IntegrityMask {
    pub fn from_flags(flags: &[IntegrityFlag]) -> Self {
        IntegrityMask(flags.iter().fold(0, |m, f| m | f.bit()))
    }

    /// Decodifica `(mascara_v, mascara)`; rechaza otra version y bits fuera de 0..=5.
    pub fn decode(version: u32, value: u32) -> Result<Self, MaskError> {
        if version != MASK_VERSION {
            return Err(MaskError::UnsupportedVersion(version));
        }
        if value > MASK_MAX {
            return Err(MaskError::UnknownBits(value & !MASK_MAX));
        }
        Ok(IntegrityMask(value))
    }

    pub const fn bits(self) -> u32 {
        self.0
    }

    pub const fn has(self, f: IntegrityFlag) -> bool {
        self.0 & f.bit() != 0
    }

    /// `true` si no fallo ningun control (`ok` solo si ademas el build esta en el manifiesto: lo decide el servidor).
    pub const fn is_clean(self) -> bool {
        self.0 == 0
    }

    pub fn flags(self) -> Vec<IntegrityFlag> {
        IntegrityFlag::ALL
            .into_iter()
            .filter(|f| self.has(*f))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn positions_are_frozen() {
        let expected = [
            ("sig_invalid", 1),
            ("pack_hash_mismatch", 2),
            ("debugger_seen", 4),
            ("dyld_env", 8),
            ("clock_tamper", 16),
            ("unsigned_build", 32),
        ];
        for (f, (name, bit)) in IntegrityFlag::ALL.into_iter().zip(expected) {
            assert_eq!((f.name(), f.bit()), (name, bit));
        }
    }

    #[test]
    fn every_bit_round_trips() {
        for f in IntegrityFlag::ALL {
            let m = IntegrityMask::decode(1, f.bit()).unwrap();
            assert_eq!(m.flags(), vec![f]);
            assert_eq!(IntegrityMask::from_flags(&[f]), m);
        }
        assert!(IntegrityMask::decode(1, 0).unwrap().is_clean());
        assert_eq!(IntegrityMask::decode(1, 63).unwrap().flags().len(), 6);
    }

    #[test]
    fn rejects_other_versions_and_unknown_bits() {
        assert_eq!(
            IntegrityMask::decode(2, 0),
            Err(MaskError::UnsupportedVersion(2))
        );
        assert_eq!(
            IntegrityMask::decode(1, 64),
            Err(MaskError::UnknownBits(64))
        );
        assert_eq!(
            IntegrityMask::decode(1, 127),
            Err(MaskError::UnknownBits(64))
        );
    }
}
